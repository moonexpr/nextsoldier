-- info_annotator: the controller of NextBot2's ephemeral nav annotations
-- (docs/nav-annotations-plan.md), as tf_gamerules is TF2's rules: one a map holds, its own where a
-- mapper placed one (its keyvalues and I/O), else one NextBot2 makes as the map loads and again
-- after a cleanup. Everything reaches the annotations through it, nextbot2.world.Annotator():
-- it holds them (nextbot2.world.annotations, its state), expires them as it thinks, and tells
-- each bot what binds it.
--   Keyvalues  avoidfactor, preferfactor (a drop's factor when it gives none), startdisabled
--   Inputs     Enable, Disable, Drop ("kind target radius [life]": at the named entity, binding
--              every bot, named for it), Remove (a name), RemoveAll
--   Outputs    OnDropped, OnExpired (the annotation's name as the parameter)
ENT.Type = "point"
ENT.Base = "base_point"

local Annotations = nextbot2.world.annotations

-- how often it looks for annotations whose life ended
local EXPIRE_INTERVAL = 0.25

local current = NULL

-- The nav areas within radius of pos, as ids.
local function Find (pos, radius)
	local ids = {}
	for _, area in ipairs (navmesh.Find (pos, radius, radius, radius)) do ids [#ids + 1] = area:GetID () end
	return ids
end

-- The map's annotator, made where it has none.
function nextbot2.world.Annotator ()
	if IsValid (current) then return current end
	local made = ents.Create ("info_annotator")
	made:Spawn ()
	return made
end

function ENT:KeyValue (key, value)
	-- GMod sets a map's keyvalues before Initialize
	self.keyvalues = self.keyvalues or {}
	if key == "avoidfactor" or key == "preferfactor" then
		self.keyvalues [key] = tonumber (value)
	elseif key == "startdisabled" then
		self.keyvalues.startdisabled = value == "1"
	elseif key == "OnDropped" or key == "OnExpired" then
		self:StoreOutput (key, value)
	end
end

function ENT:Initialize ()
	self.keyvalues = self.keyvalues or {}
	self.set = Annotations.New (
		{
			find = Find,
			defaults = { avoid = self.keyvalues.avoidfactor, prefer = self.keyvalues.preferfactor }
		}
	)
	self.set:SetEnabled (not self.keyvalues.startdisabled)
	-- a map with two: the first holds, as a second gamerules proxy would not take over
	if not IsValid (current) then current = self end
end

-- Drop(spec) -> the annotation (nextbot2.world.annotations' Drop, now the clock's).
function ENT:Drop (spec)
	local note = self.set:Drop (spec, CurTime ())
	self:TriggerOutput ("OnDropped", self, note.name or "")
	return note
end

-- What binds bot, as one told { version, closed, factors, must }.
function ENT:For (bot)
	local host = nextbot2.host and nextbot2.host.current
	local team = host and host:TeamOf (bot) or bot:Team ()
	return self.set:For ({ class = bot:GetClass (), ent = bot, player = bot:IsPlayer (), team = team })
end

function ENT:Think ()
	for _, note in ipairs (self.set:Expire (CurTime ())) do
		self:TriggerOutput ("OnExpired", self, note.name or "")
	end
	self:NextThink (CurTime () + EXPIRE_INTERVAL)
	return true
end

-- A map's Drop: "kind target radius [life]".
function ENT:DropFromMap (value)
	local kind, target, radius, life = string.match (value or "", "^%s*(%S+)%s+(%S+)%s+(%S+)%s*(%S*)")
	local at = target and ents.FindByName (target) [1]
	if not IsValid (at) then
		ErrorNoHalt ("info_annotator: Drop names no entity '" .. tostring (target) .. "'\n")
		return
	end
	local ok, err = pcall (self.Drop, self,
		{ kind = kind, pos = at:GetPos (), radius = tonumber (radius), life = tonumber (life), name = target })
	if not ok then ErrorNoHalt ("info_annotator: " .. tostring (err) .. "\n") end
end

function ENT:AcceptInput (name, activator, caller, value)
	if name == "Enable" then
		self.set:SetEnabled (true)
	elseif name == "Disable" then
		self.set:SetEnabled (false)
	elseif name == "Drop" then
		self:DropFromMap (value)
	elseif name == "Remove" then
		self.set:RemoveNamed (value)
	elseif name == "RemoveAll" then
		self.set:RemoveAll ()
	else
		return false
	end
	return true
end

-- NextBot2 makes one where a map has none, as the map loads and again after a cleanup removes it.
hook.Add ("InitPostEntity", "nextbot2.info_annotator", function () nextbot2.world.Annotator () end)
hook.Add ("PostCleanupMap", "nextbot2.info_annotator", function () nextbot2.world.Annotator () end)
