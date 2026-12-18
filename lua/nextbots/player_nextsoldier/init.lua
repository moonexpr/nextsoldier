-- player_nextsoldier: NextSoldier's soldier as a bot player, the input controller of a NextBot2 player
-- class (nextbot2.player, on base_nextbot_player), as base_nextsoldier is the soldier as an NPC. A
-- folder of this file and the four it includes, the server's alone: its half of the soldier port
-- over a bot player (sv_port.lua, nextsoldier.behavior.PORT whole), its walks and hops
-- (sv_walk.lua), its legs (sv_legs.lua: NextLegs' port) and its threats (sv_threats.lua:
-- nextsoldier.behavior.danger's tiers). It reads foundation, NextBot2 and NextSoldier alone, so any
-- mode can field it; a mode's own soldier bot player derives from it (BOT.Base = "player_nextsoldier":
-- WetSands' player_beachbot) and adds what is the mode's (its war, its routes, its arms).
--
-- Each part returns its Extend (Port[, facts]), which defines its methods on a port class: this
-- file applies them to its own (BOT.soldierPort), and a derived class's parts include the same
-- files by their LUA path and apply them to its own port class, before what is the mode's. A
-- part included again defines its methods afresh, so a reload reaches a live bot player's port.
--
-- What it does as a soldier is the mode's to run: it has no root of its own (GetRootAction), its
-- tree inserted by whoever enlists it (Enlisted, with an entry { soldier, intention }); its
-- components are the engine's own (GetComponentClass). Its port walks on base_nextbot_player's kept
-- move (FollowPath), judges threats on the vision its class opts into (BOT.Vision, A-05's) and is
-- armed by the player's own class (EquipKit). Nothing in the class looks or steers on its own: each
-- look (WetSands' LookAround, run by its war's calendar), the mode calls the port's Steer (now),
-- which lays its kept move, then its vision's Look () and hands TellSight (me, vision:Events ())
-- what it saw; a mode that makes neither call leaves the vision unread and the bot player standing.
local Player = nextbot2.player
local CLASS_NAME = "player_nextsoldier"

-- What its vision tells of the contact it settled on and lost (the binary's names).
local CONTACT, CONTACT_LOST, LOOKED = "OnContact", "OnContactLost", "OnLooked"

--- `"base_nextbot_player"`, NextBot2's root class, which gives it `base_nextbot2`'s interface on a
--- player.
---@type string
BOT.Base = Player.ROOT_CLASS

--- A soldier's sight, the vision its class opts into (base_nextbot_player's `BOT.Vision`): TF2's
--- bot players see 4000 units across 90 degrees, notice an enemy within 256 whichever way they face, keep
--- one out of sight 5 seconds, and recognize one they see in a fifth of a second.
---@type table
BOT.Vision = { range = 4000, fieldOfView = 90, noticeNear = 256, memory = 5, reaction = 0.2, cullByPVS = true }

-- The port class is one table kept across a reload of the class and filled again in place, so a
-- live bot player's port takes the new methods at once. A port's metatable is the class itself.
local registered = Player.IsRegistered (CLASS_NAME) and Player.Get (CLASS_NAME)
local SoldierPort = registered and rawget (registered, "soldierPort") or {}
for key in pairs (SoldierPort) do SoldierPort [key] = nil end

--- Its half of the soldier port over a bot player, the class of every port it makes
--- (`CreateSoldierPort`): `nextsoldier.behavior.PORT` whole, with its walk, legs and threats.
---@type table
BOT.soldierPort = SoldierPort

--- The keys its vision is made with, as its debug subject's `GetVisionParameters` answers them:
--- its class's `Vision`. A derived class whose vision is made otherwise sets its port's own.
---@type table|false
SoldierPort.VISION = BOT.Vision

include ("sv_port.lua").Extend (SoldierPort)
include ("sv_walk.lua").Extend (SoldierPort)
include ("sv_legs.lua").Extend (SoldierPort)
include ("sv_threats.lua").Extend (SoldierPort)

--- None: whoever enlists it inserts each life's tree (engine.End, then engine.Insert).
---@param me Player The bot player.
---@return nil
function BOT:GetRootAction (me) end

--- None: its components are the engine's own, as a bot player's with no class are.
---@param me Player The bot player.
---@param kind string The component.
---@return nil
function BOT:GetComponentClass (me, kind) end

-------------------------------------------------------------------------------
-- Enlisting: the entry it was enlisted with, while it is a soldier, kept in its state

--- Keeps the entry it was enlisted with: `{ soldier, intention }`, its port and its tree. The
--- measures its base gave the engine this life are let go, so its next search or dispatch gives
--- its port's.
---@param me Player The bot player.
---@param entry table The entry.
---@return nil
function BOT:Enlisted (me, entry)
	self.state.enlisted = entry
	self.state.life.measures = nil
end

--- Lets its entry go: it has no orders until enlisted again. The measures its base gave the engine
--- this life are let go, so its next search or dispatch gives its base's.
---@param me Player The bot player.
---@return nil
function BOT:Discharged (me)
	self.state.enlisted = nil
	self.state.life.measures = nil
end

--- The entry it was enlisted with.
---@param me Player The bot player.
---@return table? entry Nil while it is not enlisted.
function BOT:Enlistment (me) return self.state.enlisted end

--- Its body's measures, which its base gives the engine once a life before its first search or
--- dispatch: enlisted, its soldier port's (its stair step, its crouch jump, the fall it survives,
--- its hulls); else the base's.
---@param me Player The bot player.
---@return table measures As base_nextbot_player's `GetBodyMeasures` answers them.
function BOT:GetBodyMeasures (me)
	local entry = self:Enlistment (me)
	if entry then return entry.soldier:GetBodyMeasures () end
	return Player.Get (Player.ROOT_CLASS).GetBodyMeasures (self, me)
end

--- Makes its half of the soldier port over the player: the vision its class opted into, the
--- host's marksmanship (`nextbot2.host`'s `Marksmanship`), its reaction its sight's.
---@param me Player The bot player.
---@param team number The team it fights for.
---@return table soldier A port of its class's `soldierPort`.
function BOT:CreateSoldierPort (me, team)
	local marksmanship = nextbot2.host.current:Marksmanship ()
	local skill = { track = marksmanship.track, pan = marksmanship.pan, reaction = self.Vision.reaction }
	return self.soldierPort.New (me, team, self.vision, skill)
end

--- Armed anew: the player's own class dresses and arms it (`player_manager`'s `SetModel` and
--- `Loadout`), the answer of the mode it plays in.
---@param me Player The bot player.
---@return nil
function BOT:EquipKit (me)
	player_manager.RunClass (me, "SetModel")
	player_manager.RunClass (me, "Loadout")
end

-------------------------------------------------------------------------------
-- Its life

--- Begins a life again: the base's, then, enlisted, its port measures its body anew the next time
--- it is asked, since a life's hull is the gamemode's to set as it spawns.
---@param me Player The bot player.
---@return nil
function BOT:Reset (me)
	Player.Get (Player.ROOT_CLASS).Reset (self, me)
	local entry = self.state.enlisted
	if entry then entry.soldier:ForgetBodyMeasures () end
end

--- Hurt, after the game took the damage: enlisted, its vision notices whoever hurt it whichever way
--- it faces, its port keeps when, and its orders hear of it.
---@param me Player The bot player.
---@param attacker Entity Whoever hurt it.
---@param healthLeft number Its health after.
---@param damage number The damage taken.
---@return nil
function BOT:OnHurt (me, attacker, healthLeft, damage)
	local entry = self:Enlistment (me)
	if not entry then return end
	entry.soldier.hurtAt = CurTime ()
	if IsValid (attacker) and attacker ~= me then entry.soldier.vision:Hurt (attacker) end
	entry.intention:Event ("OnInjured", attacker, damage)
end

--- Tells its orders what its vision saw (but what a look cost, which a bot player never pays), and
--- the response rules its contacts (`NSPlayerContact`, `NSPlayerContactLost`).
---@param me Player The bot player.
---@param events table Its vision's events, each `{ kind, entity }`.
---@return nil
function BOT:TellSight (me, events)
	local intention = self.state.enlisted.intention
	for _, e in ipairs (events) do
		if e.kind ~= LOOKED then intention:Event (e.kind, e.entity) end
		if e.kind == CONTACT then
			hook.Run ("NSPlayerContact", me, e.entity)
		elseif e.kind == CONTACT_LOST then
			hook.Run ("NSPlayerContactLost", me, e.entity)
		end
	end
end

--- Every tick: enlisted and alive, its command is left as its VInputs made it; else it presses
--- nothing (the engine's own command for a bot player holds IN_DUCK). `bot_mimic` leaves its keys to copy
--- the host's.
---@param me Player The bot player.
---@param cmd CUserCmd Its command this tick.
---@return nil
function BOT:StartCommand (me, cmd)
	if GetConVar ("bot_mimic"):GetBool () then return end
	if self:Enlistment (me) and me:Alive () then return end
	cmd:ClearButtons ()
	cmd:ClearMovement ()
end

-- A soldier bot player as the nb2_debug layer shows it (nextbot2.debug.subjects' SUBJECT): its behaviour
-- its intention's, its vision its port's, its vision parameters its port class's.
local DebugSubject = {}
DebugSubject.__index = DebugSubject

function DebugSubject:Stack () return self.entry.intention:Stack () end
function DebugSubject:Watch (log) self.entry.intention:Watch (log) end
function DebugSubject:PathWatch () end
function DebugSubject:Vision () return self.entry.soldier.vision end
function DebugSubject:GetVisionParameters () return self.visionParameters end
function DebugSubject:Look () return nil end

--- Its subject for the debug layer while it is enlisted, one an enlistment.
---@param me Player The bot player.
---@return table? subject Nil while it is not enlisted.
function BOT:DebugSubject (me)
	local entry = self:Enlistment (me)
	if not entry then return nil end
	local subject = { entry = entry, visionParameters = self.soldierPort.VISION }
	entry.debugSubject = entry.debugSubject or setmetatable (subject, DebugSubject)
	return entry.debugSubject
end
