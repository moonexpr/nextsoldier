-- Sight, on the server: a NextBot's CLuaNextBotVision (engine.NextBotVision, in Rust:
-- native/src/nextbot/vision.rs), and the world it looks at. The vision looks, remembers, ranks
-- and tells; World is what it asks of Lua, the same for every bot: once a look whether the PVS
-- is used. The bodies it may look at are read by Rust every tick, as Lua keeps them
-- (engine.SightKeep, below); the line traced and the PVS tested are the engine's own
-- (native/src/engine_world.rs).
--
-- A vision is made for a CLuaNextBot (base_nextbot2's) or a NextSoldier bot player
-- (player.CreateNextSoldier: the AI war's) alike. A bot's vision is its IVision; a bot player's
-- leaves its IVision to its actor and is read and driven by its mode.
local GetConVar, FL_NOTARGET = GetConVar, FL_NOTARGET
local ents, ipairs, pairs, IsValid, error = ents, ipairs, pairs, IsValid, error
local hook, timer, math, engine = hook, timer, math, engine
local nextsoldier = nextsoldier
local Bots = nextsoldier.bots

module("nextsoldier.senses.sight")

-- Whether looks skip tracing what their PVS leaves out, for every bot: base_nextbot2's
-- nextbot2_vision_pvs (sv_vision.lua), read the first time a look asks.
local pvsCull = nil
-- What any of them may look at: the players, NPCs and NextBots, and what
-- else a mode marks as fought (ent.Combatant: a team's sentry). Kept as they
-- come and go, never gathered again: one created joins the tick after (what it
-- is, an NPC's class, is set after it is created), one removed leaves at once.
-- Rust reads each one's eye position and eye angles every tick (the binary's
-- engine.SightKeep roster); Lua says only what Rust cannot read: where its true
-- eyes and its centre are from that eye position (a NextBot's engine eye
-- position is its hips), and its team (its mode's), refreshed REFRESH_SECONDS
-- apart, a few each tick.
local REFRESH_SECONDS = 0.5
local combatants, places, cursor = {}, {}, 0

-- A player always (whether to see one marked notarget is the vision's); any other body only
-- while the engine counts it someone's target (FL_NOTARGET unset: a bot player's hidden
-- navigator, a NextBot planning its routes, is none).
local function IsCombatant(ent)
	if ent:IsPlayer() then return true end
	if ent:IsFlagSet(FL_NOTARGET) then return false end
	return ent:IsNPC() or ent:IsNextBot() or ent.Combatant
end

-- Another's eyes: a NextBot2's from its origin (SightEyes: no bone setup), else its EyePos.
local function EyesOf(other)
	if other.SightEyes then return other:SightEyes() end
	return other:EyePos()
end

-- The factions it is in, for the one book every vision's relations read (engine.SetFactions): a
-- player's as its mode says (a soldier's host's PlayerFactions; a mode hosting no soldiers puts
-- players in none), another's its own (GetFactions). A bot on base_nextbot2 writes its own, its
-- vision's Join and Leave.
local function FactionsOf(ent, host)
	if ent:IsPlayer() then return host.PlayerFactions and host:PlayerFactions(ent) or nil end
	if Bots[ent] or not ent.GetFactions then return nil end
	return ent:GetFactions()
end

-- What Rust is told of it: its eyes and centre from its engine eye position, its team, and the
-- factions it is in.
local function Keep(ent)
	local engine = nextsoldier.engine
	if not (engine and engine.SightKeep) then return end
	local host = nextsoldier.host.current
	local eye = ent:EyePos()
	engine.SightKeep(ent, EyesOf(ent) - eye, ent:WorldSpaceCenter() - eye, host:TeamOf(ent))
	local factions = FactionsOf(ent, host)
	if factions and engine.SetFactions then engine.SetFactions(ent, factions) end
end

local function Admit(ent)
	if IsValid(ent) and not places[ent] and IsCombatant(ent) then
		combatants[#combatants + 1] = ent
		places[ent] = #combatants
		Keep(ent)
	end
end

-- Its place taken by the last, so the list stays whole.
local function Leave(ent)
	local place = places[ent]
	if not place then return end
	local last = combatants[#combatants]
	combatants[place], places[last] = last, place
	combatants[#combatants], places[ent] = nil, nil
	local engine = nextsoldier.engine
	if engine and engine.SightLeave then engine.SightLeave(ent) end
end

hook.Add("OnEntityCreated", "nextsoldier.senses.sight", function(ent)
	timer.Simple(0, function() Admit(ent) end)
end)
hook.Add("EntityRemoved", "nextsoldier.senses.sight", Leave)

-- Each tick, the next few told again, so each is every REFRESH_SECONDS.
hook.Add("Think", "nextsoldier.senses.sight", function()
	local count = #combatants
	if count == 0 then return end
	local due = math.ceil(count * engine.TickInterval() / REFRESH_SECONDS)
	for _ = 1, math.min(due, count) do
		cursor = cursor % count + 1
		local ent = combatants[cursor]
		if IsValid(ent) then Keep(ent) end
	end
end)

-- Those already here as this loads (a reload mid-map): gathered this once.
for _, ent in ents.Iterator() do Admit(ent) end

World = {}

function World.CullsByPVS()
	pvsCull = pvsCull or GetConVar("nextbot2_vision_pvs")
	return pvsCull:GetBool()
end

-- The vision of bot (a CLuaNextBot, or a bot player player.CreateNextSoldier made), looking at
-- World as sight says: every key of sight is the host's (engine.NextBotVision parses them once,
-- and refuses a key it does not know or a value out of range, naming it): track, cullByPVS,
-- reaction and memory (seconds), range and noticeNear (units), fieldOfView (degrees), hostility
-- ("relations", the vision's own, with defaultDisposition and allyDisposition; or "teams").
-- The vision never calls into Lua: its class sets it (relations, Pin, SetUrgency) and hears
-- what changed from its Events. An error where the binary has no vision or refuses it.
function Vision(bot, sight)
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotVision) then
		error("nextsoldier.engine has no NextBotVision" .. (engine and engine.refused and ": " .. engine.refused or ""), 2)
	end
	local host = { world = World }
	for key, value in pairs(sight) do
		host[key] = value
	end
	return engine.NextBotVision(bot, host)
end
