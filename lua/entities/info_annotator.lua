-- info_annotator: the controller of NextBot2's ephemeral nav annotations
-- (docs/nav-annotations-plan.md), as tf_gamerules is TF2's rules: one a map holds, its own where a
-- mapper placed one (its kv and I/O), else one NextBot2 makes as the map loads and again
-- after a cleanup. Everything reaches the annotations through it, nav_notes.Annotator ():
-- it holds them (nav_notes, its state), expires them as it thinks, and briefs
-- each actor on what binds it.
--   kv  avoidfactor, preferfactor (a drop's factor when it gives none), startdisabled
--   Inputs     Enable, Disable, Drop ("kind target radius [life]": at the named entity, binding
--              every actor, named for it), Remove (a name), RemoveAll
--   Outputs    OnDropped, OnExpired (the annotation's name as the parameter)
--- `"point"`: a point entity, with no model and no volume.
ENT.Type = "point"
--- `"base_point"`, GMod's own point base.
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

--- The annotations held at a point, asked of the map's annotator (`ENT:FindAt`), which is made where
--- the map has none.
---@param origin Vector The point.
---@param radius number? How far round the point to look, `nav_notes.FIND_RADIUS` where it is nil.
---@return nav_notes.Found found Every annotation held there, nearest first, bound or not.
function nav_notes.FindAt (origin, radius)
	return nav_notes.Annotator ():FindAt (origin, radius)
end

local NO_NOTES = {}

--- Walks the map's annotations in drop order, as GMod's `player.Iterator` walks the players:
--- `for i, note in nav_notes.Iterator () do`. It walks the annotator's own list, so a loop builds no
--- table and the next loop sees a drop or a removal. With no annotator on the map the walk is empty,
--- and none is made. It is the server's alone.
---@return function iterator The iterator `ipairs` returns.
---@return table notes The annotations, which the caller must not change.
---@return number start The control value `0`.
function nav_notes.Iterator ()
	if not IsValid (current) then return ipairs (NO_NOTES) end
	return ipairs (current.annotations:Notes ())
end

--- The map's annotator, made where the map has none.
---@return Entity annotator The `info_annotator`.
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

--- Reads one of its keyvalues, `avoidfactor`, `preferfactor` and `startdisabled`, or stores one of
--- its outputs, `OnDropped` and `OnExpired`. The names are case-free. GMod sets a map's keyvalues
--- before `Initialize`.
---@param key string The keyvalue's name.
---@param value string Its value, as the map gives it.
---@return nil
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

-- The audience an actor is, as an annotation's filter reads it: its class, itself, whether it is a
-- player, and its team (the host's word on it where there is a host).
local function AudienceOf (bot)
	local host = nextbot2.host and nextbot2.host.current
	local team = host and host:TeamOf (bot) or bot:Team ()
	return { class = bot:GetClass (), ent = bot, player = bot:IsPlayer (), team = team }
end

-- What Filter is handed, as an audience: an actor read as above; an audience as it is.
local function AudienceOfAny (value)
	if isentity (value) then return AudienceOf (value) end
	return value
end

--- Makes its annotation set, disabled where it starts disabled. The first annotator a map holds is
--- the map's, and a second is ignored.
---@return nil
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

--- Drops an annotation now, as the set's `Drop` does, and fires `OnDropped` with its name. A spec
--- that is not one is refused with an error.
---@param spec table The annotation, as the set's `Drop` takes it.
---@return nav_notes.Note note The annotation dropped.
function ENT:Drop (spec)
	local note = self.annotations:Drop (spec, CurTime ())
	self:TriggerOutput ("OnDropped", self, note.name or "")
	return note
end

--- Tells every actor the props' parts a host judges, as the set's `SetParts` does. `nil, nil`
--- clears them.
---@param parts table? Area id to its judged links, as `graph.meshsearch`'s `told.parts`.
---@param component function? `component (id, pos)`: the component a position in judged area `id` takes.
---@return nil
function ENT:SetParts (parts, component) self.annotations:SetParts (parts, component) end

--- Removes its annotations of a name, as the `Remove` input does, for Lua.
---@param name string The name the annotations were dropped with.
---@return number removed How many it removed.
function ENT:RemoveByName (name) return self.annotations:RemoveByName (name) end

--- What binds an actor, as one told: `{ version, closed, factors, must, parts, component }`. Actors of one
--- audience share a told until an annotation changes.
---@param bot Entity The actor, read as an audience by its class, itself, whether it is a player and
--- its team (the host's `TeamOf` where there is a host).
---@return table told What binds it.
function ENT:BriefBot (bot)
	return self.annotations:BriefBot (AudienceOf (bot))
end

--- The annotations held at a point, as the set's `FindAt` finds them. Their `Filter` takes an actor or
--- an audience.
---@param origin Vector The point.
---@param radius number? How far round the point to look, `nav_notes.FIND_RADIUS` where it is nil.
---@return nav_notes.Found found Every annotation held there, nearest first, bound or not.
function ENT:FindAt (origin, radius)
	return self.annotations:FindAt (origin, radius)
end

--- What the annotations binding an actor price its path by, as a path spec's `annotations`: its told,
--- whose closed areas and factors the search reads.
---@param bot Entity The actor.
---@return table? told What binds it, or nil where no annotation prices its path.
function ENT:BriefPathCost (bot)
	local told = self:BriefBot (bot)
	if next (told.closed) == nil and next (told.factors) == nil then return nil end
	return told
end

--- Removes the annotations whose life is over and fires `OnExpired` with each one's name, four times
--- a second.
---@return boolean think True, so the engine thinks it again at the time it set.
function ENT:Think ()
	for _, note in ipairs (self.annotations:Expire (CurTime ())) do
		self:TriggerOutput ("OnExpired", self, note.name or "")
	end
	self:NextThink (CurTime () + EXPIRE_INTERVAL)
	return true
end

-- Its inputs, named as Source's entities name theirs: InputX for the input X.
--- The `Enable` input: its annotations bind actors again.
---@return nil
function ENT:InputEnable () self.annotations:SetEnabled (true) end
--- The `Disable` input: its annotations bind no actor until it is enabled. The props' parts are still
--- told, since they are facts of the floor.
---@return nil
function ENT:InputDisable () self.annotations:SetEnabled (false) end
--- The `Remove` input: removes its annotations of a name.
---@param value string The name.
---@return nil
function ENT:InputRemove (value) self.annotations:RemoveByName (value) end
--- The `RemoveAll` input: removes every annotation.
---@return nil
function ENT:InputRemoveAll () self.annotations:RemoveAll () end

--- The `Drop` input: drops an annotation at the entity named, binding every actor and named for that
--- entity. One that names no entity, or is not an annotation, drops nothing and says why in the
--- console.
---@param value string The annotation, as `"kind target radius [life]"`.
---@return nil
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

--- Routes an input to its `Input` method. Input names are case-free.
---@param name string The input's name.
---@param activator Entity What set the input off.
---@param caller Entity What fired the input.
---@param value string The input's parameter.
---@return boolean accepted True where it has the input.
function ENT:AcceptInput (name, activator, caller, value)
	local input = INPUTS [string.lower (name)]
	if not input then return false end
	input (self, value, activator, caller)
	return true
end

-- NextBot2 makes one where a map has none, as the map loads and again after a cleanup removes it.
hook.Add ("InitPostEntity", "nextbot2.info_annotator", function () nav_notes.Annotator () end)
hook.Add ("PostCleanupMap", "nextbot2.info_annotator", function () nav_notes.Annotator () end)
