-- Vision, on the server, after NextBot's IVision: everything an actor perceives, gunfire heard
-- included. A NextBot's CLuaNextBotVision (engine.SetupVision, in Rust:
-- native/src/nb_vision/nextbot_vision.rs), and the world it looks at. The vision looks, remembers,
-- ranks and tells, and never calls into Lua. The bodies it may look at are read by Rust every tick,
-- as Lua keeps them (engine.AddVisibleBody, below); the line traced and the PVS tested are the
-- engine's own (native/src/engine/world.rs); whether looks cull by the PVS is one setting for
-- the server, which base_nextbot2's nextbot2_vision_pvs tells it (engine.SetCullByPVS).
--
-- A vision is made for a CLuaNextBot (base_nextbot2's) or a NextSoldier bot player
-- (engine.CreateBotPlayer: the AI war's) alike. An actor's vision is its IVision; a bot player's
-- leaves its IVision to its component (nextbot2.player.Vision) and is read and driven by its mode.
local FL_NOTARGET = FL_NOTARGET
local ents, ipairs, pairs, IsValid, error = ents, ipairs, pairs, IsValid, error
local hook, timer, math, engine = hook, timer, math, engine
local nextbot2 = nextbot2
local NPCs = nextbot2.npc

module ("nextbot2.vision")

-- Hearing gunfire (TF2's CTFBot::OnWeaponFired): a soldier who hears a shot
-- within HEARING_RANGE (tf_bot_notice_gunfire_range) turns to look, and its
-- own sight does the rest. An enemy's shot, or one from no side: at the
-- shooter. An ally's: HEARING_AIM_REACH along its aim, toward what it fights.
-- A listener is { team, pos }; a shot is { team (nil: no side), pos, dir
-- (a unit vector) }.
--- How far away a shot is heard, in units.
HEARING_RANGE = 3000
--- How far along an ally's shot a listener looks on hearing it, toward what the ally fights, in units.
HEARING_AIM_REACH = 1000

--- Where a listener looks on hearing a shot. At an enemy's shot, or one from no side, it looks at the
--- shooter; at an ally's, `HEARING_AIM_REACH` along the shot's aim.
---@param listener table The one who hears, as `{ team, pos }`.
---@param shot table The shot, as `{ team, pos, dir }`: `team` nil for a shot from no side, `dir` a unit
--- vector.
---@return table? look The point it looks at, as `{ x, y, z }`, or nil where the shot is out of earshot.
function HeardLookAt (listener, shot)
	local dx, dy, dz = shot.pos.x - listener.pos.x, shot.pos.y - listener.pos.y, shot.pos.z - listener.pos.z
	if dx * dx + dy * dy + dz * dz > HEARING_RANGE * HEARING_RANGE then return nil end
	if shot.team == nil or shot.team ~= listener.team then return shot.pos end
	return
	{
		x = shot.pos.x + shot.dir.x * HEARING_AIM_REACH,
		y = shot.pos.y + shot.dir.y * HEARING_AIM_REACH,
		z = shot.pos.z + shot.dir.z * HEARING_AIM_REACH
	}
end

-- What any of them may look at: the players, NPCs and NextBots, and what
-- else a mode marks as fought (ent.Combatant: a team's sentry). Kept as they
-- come and go, never gathered again: one created joins the tick after (what it
-- is, an NPC's class, is set after it is created), one removed leaves at once.
-- Rust reads each one's eye position and eye angles every tick (the binary's
-- engine.AddVisibleBody roster); Lua says only what Rust cannot read: where its true
-- eyes and its centre are from that eye position (a NextBot's engine eye
-- position is its hips), and its team (its mode's), refreshed REFRESH_SECONDS
-- apart, a few each tick.
local REFRESH_SECONDS = 0.5
local combatants, places, cursor = {}, {}, 0

-- A player always (whether to see one marked notarget is the vision's); any other body only
-- while the engine counts it someone's target (FL_NOTARGET unset: a hidden helper body, a
-- NextBot that only stands in for another, is none).
local function IsCombatant (ent)
	if ent:IsPlayer () then return true end
	if ent:IsFlagSet (FL_NOTARGET) then return false end
	return ent:IsNPC () or ent:IsNextBot () or ent.Combatant
end

-- Another's eyes: a NextBot2's from its origin (GetEyePoint: no bone setup), else its EyePos.
local function EyesOf (other)
	if other.GetEyePoint then return other:GetEyePoint () end
	return other:EyePos ()
end

--- The factions an entity is in, as every vision reads them. A bot player's are its own, from its
--- input controller's `GetFactions`: its mode's, then those it joined. Another player's are what its
--- mode says through a soldier's host's `PlayerFactions`, and a mode that hosts no soldiers puts
--- players in none. Any other body's are its own `GetFactions ()`.
---@param ent Entity The body asked of.
---@return table? factions A list of faction names, or nil for a body in none.
function Factions (ent)
	if ent:IsPlayer () then
		local inputController = nextbot2.player and nextbot2.player.InputController (ent)
		if inputController then return inputController:GetFactions (ent) end
		local host = nextbot2.host.current
		return host.PlayerFactions and host:PlayerFactions (ent) or nil
	end
	if not ent.GetFactions then return nil end
	return ent:GetFactions ()
end

-- The factions it is in, for the one book every vision's relations read (engine.SetFactions). A
-- actor on base_nextbot2 writes its own, its vision's Join and Leave.
local function FactionsOf (ent)
	if NPCs [ent] then return nil end
	return Factions (ent)
end

-- What Rust is told of it: its eyes and centre from its engine eye position, its team, and the
-- factions it is in.
local function Keep (ent)
	local engine = nextbot2.engine
	if not (engine and engine.AddVisibleBody) then return end
	local host = nextbot2.host.current
	local eye = ent:EyePos ()
	engine.AddVisibleBody (ent, EyesOf (ent) - eye, ent:WorldSpaceCenter () - eye, host:TeamOf (ent))
	local factions = FactionsOf (ent)
	if factions and engine.SetFactions then engine.SetFactions (ent, factions) end
end

local function Admit (ent)
	if IsValid (ent) and not places [ent] and IsCombatant (ent) then
		combatants [#combatants + 1] = ent
		places [ent] = #combatants
		Keep (ent)
	end
end

-- Its place taken by the last, so the list stays whole.
local function Leave (ent)
	local place = places [ent]
	if not place then return end
	local last = combatants [#combatants]
	combatants [place], places [last] = last, place
	combatants [#combatants], places [ent] = nil, nil
	local engine = nextbot2.engine
	if engine and engine.RemoveVisibleBody then engine.RemoveVisibleBody (ent) end
end

hook.Add ("OnEntityCreated", "nextbot2.vision", function (ent)
	timer.Simple (0, function () Admit (ent) end)
end)
hook.Add ("EntityRemoved", "nextbot2.vision", Leave)

-- Each tick, the next few told again, so each is every REFRESH_SECONDS.
hook.Add ("Think", "nextbot2.vision", function ()
	local count = #combatants
	if count == 0 then return end
	local due = math.ceil (count * engine.TickInterval () / REFRESH_SECONDS)
	for _ = 1, math.min (due, count) do
		cursor = cursor % count + 1
		local ent = combatants [cursor]
		if IsValid (ent) then Keep (ent) end
	end
end)

-- Those already here as this loads (a reload mid-map): gathered this once.
for _, ent in ents.Iterator () do Admit (ent) end

-- engine.SetupVision parses sight's keys once, and refuses a key it does not know or a value out
-- of range, naming it.
--- Makes an actor's vision, the binary's `CLuaNextBotVision`. The vision never calls into Lua: the actor's
--- class sets it (its relations, `Pin`, `SetUrgency`) and hears what changed from its events. It is
--- an error where the binary has no vision, and where it refuses `sight`.
---@param bot Entity A `base_nextbot2` entity, or a bot player `nextbot2.engine.CreateBotPlayer` made.
---@param sight table How it sees: `track`, `cullByPVS`, `reaction` and `memory` (seconds), `range` and
--- `noticeNear` (units), `fieldOfView` (degrees), and `hostility`, either `"relations"` (with
--- `defaultDisposition` and `allyDisposition`) or `"teams"`. A key it does not know, or a value out of
--- range, is refused by name.
---@return userdata vision The vision's handle.
function Vision (bot, sight)
	local engine = nextbot2.engine
	if not (engine and engine.SetupVision) then
		error ("nextbot2.engine has no SetupVision" .. (engine and engine.refused and ": " .. engine.refused or ""), 2)
	end
	local host = {}
	for key, value in pairs (sight) do
		host [key] = value
	end
	return engine.SetupVision (bot, host)
end
