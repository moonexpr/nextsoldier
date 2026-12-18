-- info_annotator: the controller of NextBot2's ephemeral nav annotations
-- (docs/nav-annotations-plan.md), as tf_gamerules is TF2's rules: one a map holds, its own where a
-- mapper placed one (its kv and I/O), else one NextBot2 makes as the map loads and again
-- after a cleanup. Everything reaches the annotations through it, nav_notes.Annotator ():
-- it holds them (nav_notes, its state), expires them as it thinks, and briefs
-- each bot on what binds it.
--   kv  avoidfactor, preferfactor (a drop's factor when it gives none), startdisabled
--   Inputs     Enable, Disable, Drop ("kind target radius [life]": at the named entity, binding
--              every bot, named for it), Remove (a name), RemoveAll
--   Outputs    OnDropped, OnExpired (the annotation's name as the parameter)
ENT.Type = "point"
ENT.Base = "base_point"

-- The annotator is the server's: GMod runs this file on clients too, which make none and read
-- nothing of nav_notes (the server alone requires it).
if CLIENT then return end

local Annotations = nav_notes

-- how often it looks for annotations whose life ended
local EXPIRE_INTERVAL = 0.25

local current = NULL

-- The nav areas within radius of pos, as ids.
local function AreasNear (pos, radius)
	local ids = {}
	for _, area in ipairs (navmesh.Find (pos, radius, radius, radius)) do ids [#ids + 1] = area:GetID () end
	return ids
end

-- The notes at origin on the map's annotator, to iterate and filter: nav_notes.FindAt (origin[, radius]).
function nav_notes.FindAt (origin, radius)
	return nav_notes.Annotator ():FindAt (origin, radius)
end

local NO_NOTES = {}

-- The map's notes in drop order, walked as GMod's player.Iterator walks its players: for i, note
-- in nav_notes.Iterator () do. The server's alone. It walks the annotator's own list, so no
-- table is built for a loop and a drop or a removal is seen by the next loop; with no annotator
-- the walk is empty and none is made.
function nav_notes.Iterator ()
	if not IsValid (current) then return ipairs (NO_NOTES) end
	return ipairs (current.annotations:Notes ())
end

-- The map's annotator, made where it has none.
function nav_notes.Annotator ()
	if IsValid (current) then return current end
	local made = ents.Create ("info_annotator")
	made:Spawn ()
	return made
end

-- A keyvalue's text as what it holds; a factor that is no number is none, so the default holds.
local function ParseNumber (value) return tonumber (value) end
-- as Source reads a flag (atoi): a whole number other than 0
local function ParseFlag (value) return (tonumber (value) or 0) ~= 0 end

-- Its keyvalues by their lower-case names (a map's are case-free), each with its parser.
local KEYVALUES =
{
	avoidfactor   = ParseNumber,
	preferfactor  = ParseNumber,
	startdisabled = ParseFlag
}

-- Its outputs by their lower-case names, each to the name it is fired by (GMod keeps an output
-- under the name it is stored by).
local OUTPUTS = { ondropped = "OnDropped", onexpired = "OnExpired" }

function ENT:KeyValue (key, value)
	key = string.lower (key)
	-- GMod sets a map's keyvalues before Initialize
	self.kv = self.kv or {}
	if KEYVALUES [key] then
		self.kv [key] = KEYVALUES [key] (value)
	elseif OUTPUTS [key] then
		self:StoreOutput (OUTPUTS [key], value)
	end
end

-- The audience a bot is, as an annotation's filter reads it: its class, itself, whether it is a
-- player, and its team (the host's word on it where there is a host).
local function AudienceOf (bot)
	local host = nextbot2.host and nextbot2.host.current
	local team = host and host:TeamOf (bot) or bot:Team ()
	return { class = bot:GetClass (), ent = bot, player = bot:IsPlayer (), team = team }
end

-- What Filter is handed, as an audience: a bot read as above; an audience as it is.
local function AudienceOfAny (value)
	if isentity (value) then return AudienceOf (value) end
	return value
end

function ENT:Initialize ()
	self.kv = self.kv or {}
	self.annotations = Annotations.New (
		{
			areasNear  = AreasNear,
			audienceOf = AudienceOfAny,
			defaults   = { avoid = self.kv.avoidfactor, prefer = self.kv.preferfactor }
		}
	)
	self.annotations:SetEnabled (not self.kv.startdisabled)
	-- a map with two: the first holds, as a second gamerules proxy would not take over
	if not IsValid (current) then current = self end
end

-- Drop(spec) -> the annotation (nav_notes' Drop, now the clock's).
function ENT:Drop (spec)
	local note = self.annotations:Drop (spec, CurTime ())
	self:TriggerOutput ("OnDropped", self, note.name or "")
	return note
end

--- Tells every bot the props' parts a host judges, as the set's `SetParts` does. `nil, nil`
--- clears them.
---@param parts table? Area id to its judged links, as `graph.meshsearch`'s `told.parts`.
---@param component function? `component (id, pos)`: the component a position in judged area `id` takes.
---@return nil
function ENT:SetParts (parts, component) self.annotations:SetParts (parts, component) end

--- Removes its annotations of a name, as the `Remove` input does, for Lua.
---@param name string The name the annotations were dropped with.
---@return number removed How many it removed.
function ENT:RemoveByName (name) return self.annotations:RemoveByName (name) end

-- What binds bot, as one told { version, closed, factors, must, parts, component }.
function ENT:BriefBot (bot)
	return self.annotations:BriefBot (AudienceOf (bot))
end

-- The notes at origin (nav_notes' FindAt): every note held, which Filter narrows by a bot.
function ENT:FindAt (origin, radius)
	return self.annotations:FindAt (origin, radius)
end

-- What the annotations binding bot price its path by, as a path spec's annotations (the told's
-- closed areas and factors), or nil where none prices it.
function ENT:BriefPathCost (bot)
	local told = self:BriefBot (bot)
	if next (told.closed) == nil and next (told.factors) == nil then return nil end
	return told
end

function ENT:Think ()
	for _, note in ipairs (self.annotations:Expire (CurTime ())) do
		self:TriggerOutput ("OnExpired", self, note.name or "")
	end
	self:NextThink (CurTime () + EXPIRE_INTERVAL)
	return true
end

-- Its inputs, named as Source's entities name theirs: InputX for the input X.
function ENT:InputEnable () self.annotations:SetEnabled (true) end
function ENT:InputDisable () self.annotations:SetEnabled (false) end
function ENT:InputRemove (value) self.annotations:RemoveByName (value) end
function ENT:InputRemoveAll () self.annotations:RemoveAll () end

-- Drop: "kind target radius [life]", at the named entity; a bad one drops nothing and says why.
function ENT:InputDrop (value)
	local kind, target, radius, life = string.match (value or "", "^%s*(%S+)%s+(%S+)%s+(%S+)%s*(%S*)")
	local at = target and ents.FindByName (target) [1]
	if not IsValid (at) then
		ErrorNoHalt ("info_annotator: Drop names no entity '" .. tostring (target) .. "'\n")
		return
	end
	local spec = { kind = kind, pos = at:GetPos (), radius = tonumber (radius), life = tonumber (life), name = target }
	local ok, err = pcall (self.Drop, self, spec)
	if not ok then ErrorNoHalt ("info_annotator: " .. tostring (err) .. "\n") end
end

-- Its inputs by their lower-case names (a map's I/O is case-free).
local INPUTS =
{
	enable    = ENT.InputEnable,
	disable   = ENT.InputDisable,
	drop      = ENT.InputDrop,
	remove    = ENT.InputRemove,
	removeall = ENT.InputRemoveAll
}

function ENT:AcceptInput (name, activator, caller, value)
	local input = INPUTS [string.lower (name)]
	if not input then return false end
	input (self, value, activator, caller)
	return true
end

-- NextBot2 makes one where a map has none, as the map loads and again after a cleanup removes it.
hook.Add ("InitPostEntity", "nextbot2.info_annotator", function () nav_notes.Annotator () end)
hook.Add ("PostCleanupMap", "nextbot2.info_annotator", function () nav_notes.Annotator () end)
