-- Sight, on the server: a NextBot's CLuaNextBotVision (engine.NextBotVision, in Rust:
-- native/src/nextbot/vision.rs), and the world it looks at. The vision looks, remembers, ranks
-- and tells; World is what it asks of Lua, the same for every bot: once a game tick the bodies
-- it may look at, once a look whether the PVS is used. The line traced and the PVS tested are
-- the engine's own (native/src/engine_world.rs).
--
-- A vision is made for a CLuaNextBot (base_nextbot2's) or a NextSoldier bot player
-- (player.CreateNextSoldier: the AI war's) alike. A bot's vision is its IVision; a bot player's
-- leaves its IVision to its actor and is read and driven by its mode.
local GetConVar, FL_NOTARGET = GetConVar, FL_NOTARGET
local ents, ipairs, IsValid, error = ents, ipairs, IsValid, error
local hook, timer = hook, timer
local HUGE = math.huge
local nextsoldier = nextsoldier

module("nextsoldier.senses.sight")

-- Whether looks skip tracing what their PVS leaves out, for every bot: base_nextbot2's
-- nextbot2_vision_pvs (sv_vision.lua), read the first time a look asks.
local pvsCull = nil
-- What any of them may look at: the players, NPCs and NextBots, and what
-- else a mode marks as fought (ent.Combatant: a team's sentry), gathered
-- once a COMBATANTS_EVERY seconds for every bot's looks; one created between
-- joins them the tick after (Admit), so a newcomer is not unseen for a second.
local COMBATANTS_EVERY = 1
local combatants, members, combatantsAt = {}, {}, -HUGE

local function IsCombatant(ent)
	return ent:IsPlayer() or ent:IsNPC() or ent:IsNextBot() or ent.Combatant
end

local function Combatants(now)
	if now - combatantsAt < COMBATANTS_EVERY then return combatants end
	combatants, members, combatantsAt = {}, {}, now
	for _, ent in ents.Iterator() do
		if IsCombatant(ent) then
			combatants[#combatants + 1] = ent
			members[ent] = true
		end
	end
	return combatants
end

local function Admit(ent)
	if IsValid(ent) and not members[ent] and IsCombatant(ent) then
		combatants[#combatants + 1] = ent
		members[ent] = true
	end
end

-- the tick after: what it is (an NPC's class, a sentry's mark) is set after it is created
hook.Add("OnEntityCreated", "nextsoldier.senses.sight", function(ent)
	timer.Simple(0, function() Admit(ent) end)
end)

-- Another's eyes: a soldier's own, else its EyePos.
local function EyesOf(other)
	if other.GetEyePosition then return other:GetEyePosition() end
	return other:EyePos()
end

World = {}

-- The bodies it may look at as of this game time (Rust asks once a tick, for every bot): the
-- players, NPCs and NextBots that are alive and may be targeted, as a flat array of eleven
-- numbers each: the entity's index, its centre, its eyes, the way it faces and the team it
-- fights for (the host's TeamOf). A dead bot is in none, so it looks at nothing.
function World.Snapshot(_, bot, now)
	local host, out, n = nextsoldier.host.current, {}, 0
	for _, ent in ipairs(Combatants(now)) do
		if IsValid(ent) and ent:Health() > 0 and not ent:IsFlagSet(FL_NOTARGET) then
			local center, eyes, facing = ent:WorldSpaceCenter(), EyesOf(ent), ent:GetForward()
			out[n + 1], out[n + 2], out[n + 3], out[n + 4] = ent:EntIndex(), center.x, center.y, center.z
			out[n + 5], out[n + 6], out[n + 7] = eyes.x, eyes.y, eyes.z
			out[n + 8], out[n + 9], out[n + 10] = facing.x, facing.y, facing.z
			out[n + 11] = host:TeamOf(ent)
			n = n + 11
		end
	end
	return out
end

function World.CullsByPVS()
	pvsCull = pvsCull or GetConVar("nextbot2_vision_pvs")
	return pvsCull:GetBool()
end

-- The vision of bot (a CLuaNextBot, or a bot player player.CreateNextSoldier made), looking at
-- World and asking opinion (Disposition, MoreDangerous, Urgency, Looked: engine.NextBotVision's)
-- as sight says: track (its alpha-beta-gamma gains) and cullByPVS, and, each in place of the
-- base's where given, reaction and memory (seconds), range and noticeNear (units), fieldOfView
-- (degrees) and hostility ("opinion": opinion's Disposition; "teams": game teams apart are
-- enemies, by each body's team, with no call into Lua). An error where the binary has no vision
-- or refuses it.
function Vision(bot, opinion, sight)
	local engine = nextsoldier.engine
	if not (engine and engine.NextBotVision) then
		error("nextsoldier.engine has no NextBotVision" .. (engine and engine.refused and ": " .. engine.refused or ""), 2)
	end
	return engine.NextBotVision(bot, {
		world = World,
		opinion = opinion,
		cullByPVS = sight.cullByPVS,
		track = sight.track,
		reaction = sight.reaction,
		memory = sight.memory,
		range = sight.range,
		fieldOfView = sight.fieldOfView,
		noticeNear = sight.noticeNear,
		hostility = sight.hostility,
	})
end
