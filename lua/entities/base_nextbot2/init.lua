-- base_nextbot2, server side: the composition root. It builds the NPC's components into
-- self.state, puts its root in the engine's Behavior and owns its life; each component's
-- state and update are its own file's:
--   net     shared.lua      what the clients are told
--   loco    locomotion/sv_locomotion   state.loco: the path followed, climbs
--   jumps   locomotion/sv_jumps        state.jumps: ledges, gaps, vaults, hops (climbs it asks
--                                      for)
--   body    body/sv_body               self.body: hull, posture, animation
--   vision  vision/sv_vision           self.vision: what it sees and hears, its enemy; and its
--                                      attention, what its head looks at
--   speech  body/sv_speech             what it says by the response rules (ENT:SpeakConcept), and
--                                      the line played
--   melee   body/sv_melee              what it measures of a victim for a swing's blow
--                                      (MeleeInterval)
--   root    behavior/sv_main           its behaviour, at its Behavior's top (ENT.Behavior)
--   life    here            alive, lingering, its death sequence
-- The NPC is their mediator: each component is an object behind its interface
-- (nextbot2.components.INTERFACES), reached only by this file and its own folder's, and asks
-- the NPC for anything of another (tests/lua/architecture_test.lua holds every file to it). So
-- any implementation can stand in: the native one, a stand-in for one turned off
-- (ENT.NextBotFeatures), or a class's own (ENT.NextBotOverrideComponents).
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
AddCSLuaFile ("sh_helpers.lua")
AddCSLuaFile ("body/cl_smooth.lua")
include ("shared.lua")
local Loco = include ("locomotion/sv_locomotion.lua")
local Jumps = Loco.Jumps
local Body = include ("body/sv_body.lua")
local Vision = include ("vision/sv_vision.lua")
local Speech = include ("body/sv_speech.lua")
include ("body/sv_melee.lua")
include ("behavior/sv_main.lua")
include ("behavior/sv_travel.lua")

local Action = nextbot2.behavior.action
local Battery = nextbot2.behavior.battery
local Components = nextbot2.components
local Standins = nextbot2.components.standins
-- The mode hosting the NPC gives what NextSoldier does not read for itself.
local Host = nextbot2.host
-- The live NPCs on the base, which others' noises reach.
local NPCs = nextbot2.npc

-- What lasts one life (Reset begins another).
local function Life ()
	return
	{
		alive = true,
		-- seconds its body stays once dead (Linger), when it does not ragdoll
		linger = 0,
		-- the sequence its body plays out as it dies (DeathSequence), or nil
		deathSequence = nil
	}
end

-- What it runs, by name in action_registry: its behaviour, the action at its Behavior's root
-- (sv_main's NextBot2, or a class's deriving from it). Legs, the tree beside it (L4D2's
-- survivors' legs: its intention runs them after its behaviour and tells them the engine's
-- events after it), are no part of the base: an NPC that wants them equips them itself, once it
-- has spawned, with nextbot2.engine.InsertGroup (bot, action, me).
--- The name, in `action_registry`, of the action at the root of its behaviour: `"NextBot2"`, or a
--- class's own deriving from it.
ENT.Behavior = "NextBot2"

-- What it is built of (nextbot2.components): the native implementations by default.
-- ENT.NextBotFeatures says which of the four a class has. A class names the ones it changes
-- (ENT.NextBotFeatures = { vision = false }) and has the rest as its base does: GMod merges a
-- class's tables with its base's. One turned off is built as its stand-in
-- (nextbot2.components.standins):
--   behavior    no root adopted: GMod's CLuaBehaviour stays, calling BehaveStart and
--               BehaveUpdate, where the class drives it (or from Think); no legs
--   locomotion  no path or climb (asking for one is an error); GMod's own self.loco is set
--               from its profile and paced as ever, and the engine still moves it
--   body        its model, blood and hull, but no CLuaNextBotBody: the engine's IBody stays
--               and calls BodyUpdate, where the class animates it; it never crouches
--   vision      no CLuaNextBotVision, nor the engine's own IVision: it sees and hears no one,
--               so it has no enemy and its class is told of none, and its head turns to nothing
-- ENT.NextBotOverrideComponents gives a class's own implementation of locomotion, body or vision, each
-- { make = function(bot) -> an object answering its interface, needs = { names } }
-- (ENT.NextBotOverrideComponents = { vision = { make = MyVision.New } }); its behaviour it names in
-- ENT.Behavior. A spawn is refused where a kept implementation needs one turned off (the
-- native locomotion needs a body), the class needs one (NeededComponents), or one is both
-- off and given; and where what an implementation makes does not answer its interface.
--- Which of its four components it has, `behavior`, `locomotion`, `body` and `vision`, each true by
--- default. A class names only the ones it changes (`{ vision = false }`); each one turned off is
--- built as a stand-in that does nothing.
---@type table
ENT.NextBotFeatures =
{
	behavior = true,
	locomotion = true,
	body = true,
	vision = true
}
--- A class's own implementation of `locomotion`, `body` or `vision`, each `{ make, needs }`: `make
--- (bot)` makes the component and `needs` lists the components it cannot run without. Nil by default.
---@type table?
ENT.NextBotOverrideComponents = nil

-- The base's own implementations, by component.
local NATIVE =
{
	[Components.LOCOMOTION] = Loco.NATIVE,
	[Components.BODY] = Body.NATIVE,
	[Components.VISION] = Vision.NATIVE
}

--- True: its looks skip tracing toward what its PVS leaves out. The convar `nextbot2_vision_pvs`
--- turns it off for every NPC.
ENT.CullByPVS = true

-- A full battery of its profile's (BatteryDefaults).
local function NewBattery (bot)
	local profile = bot.BatteryDefaults
	return Battery.New (
		{
			capacity = profile.Capacity,
			recharge = profile.Recharge,
			empty = profile.Empty,
			recovered = profile.Recovered
		}
	)
end

-- Says why an NPC cannot be one and has it removed next tick: what it needs is missing.
local function Refuse (bot, why)
	ErrorNoHalt (bot:GetClass () .. ": " .. why .. "; removed\n")
	SafeRemoveEntityDelayed (bot, 0)
end

-------------------------------------------------------------------------------
-- The NPC: setup, life

--- Builds the NPC: its profile first, which the class has its say over (`OnProfile`), then its
--- health and each component from its part of the profile, and last its root in the engine's
--- behaviour. An NPC that cannot be built (no binary, a component refused) prints why and is removed
--- next tick, its `self.state` unset or incomplete. A class with more calls it through first, then
--- builds its own.
---@return nil
function ENT:Initialize ()
	local engine = nextbot2.engine
	if not (engine and engine.SetupNextBot2) then
		local refused = engine and engine.refused
		Refuse (self, "base_nextbot2 needs NextSoldier's binary (nextbot2.engine"
			.. (refused and ": " .. refused or ", not loaded") .. ")")
		return
	end
	-- what it is built of: its class's features and its own, refused where what it keeps
	-- needs what it turned off
	local parts, refusal = Components.Parts (
		{
			features = self.NextBotFeatures,
			given = self.NextBotOverrideComponents,
			needed = self:NeededComponents (),
			native = NATIVE,
			standin = Standins.SPECS
		}
	)
	if not parts then
		Refuse (self, "its components were refused: " .. refusal)
		return
	end
	-- the engine's components (self.loco is GMod's own; self.body, self.vision and
	-- self.intention are made over them below), its IVision left unmade: made, the engine
	-- updates it, so only the native vision makes it, as it takes its place
	if engine.Components then engine.Components (self, false) end
	self:SetupProfile ()
	self:OnProfile ()
	local nextbot = self.NextBotDefaults
	self:SetHealth (nextbot.SpawnHealth)
	self:SetMaxHealth (nextbot.SpawnHealth)
	-- what it walks on: under the engine's NPC mask a body on a map built for players walks a
	-- stair's bare treads, not the clip laid over them
	self:SetSolidMask (Host.current:SolidMask ())
	-- an NPC to the map: a trigger flagged for NPCs (a spawn door's) sees it only so
	self:AddFlags (FL_NPC)
	self.state = {}
	-- whether a player could see it, and when that is asked again (IsBodyShown)
	self.state.shown = { seen = false, next = 0 }
	self:SetupNWProps ()
	local state = self.state
	state.parts = parts
	-- each component made by its implementation: refused where the binary has no native one,
	-- or what one makes does not answer its interface
	local made, why = pcall (function ()
		-- its form (model, blood, hull) and what a class keeps of its own on its body
		-- (base_nextsoldier's weapons), whatever its body; then its body, over its hull
		state.body = Body.Form (self)
		self.body = parts:Make (Components.BODY, self)
		-- after its form, which sets its model
		self:SetupCache ()
		state.life = Life ()
		Loco.Configure (self)
		state.loco = parts:Make (Components.LOCOMOTION, self)
		state.jumps = Jumps.New ()
		state.battery = NewBattery (self)
		self.vision = parts:Make (Components.VISION, self)
		state.attention = Vision.Attending.New (self)
		state.speech = Speech.New ()
	end)
	if not made then
		Refuse (self, "its components were refused: " .. tostring (why))
		return
	end
	NPCs:Add (self)
	-- turned off, GMod's CLuaBehaviour stays its root
	if not parts:Kept (Components.BEHAVIOR) then return end
	-- its behaviour, in CLuaBehaviour's place: CLuaNextBot::Spawn resets the intention before
	-- it calls this, so the root holds for the NPC's life
	local adopted, why = pcall (engine.SetupNextBot2, self, self:GetRootAction (), self)
	if not adopted then
		Refuse (self, "its behaviour was refused: " .. tostring (why))
		return
	end
	state.debug = Action.DebugNpc (self, engine.Stack, engine.GroupStack)
end

--- Makes a new instance of its root action, `action_registry.New (self.Behavior)`, one per NPC. A
--- class whose root takes more than a name to make returns its own.
---@return table root The root action.
function ENT:GetRootAction () return action_registry.New (self.Behavior) end

--- A hook for the NPC's first action, which the engine starts under its root. None by default.
---@return table? action An action's instance, or nil for none.
function ENT:GetInitialAction () end

--- The components its class cannot run without, by `nextbot2.components`' names: none of the base's
--- own. Its spawn is refused where its class turned one of them off. A class that equips legs, which
--- run beside its behaviour, needs the behaviour.
---@return table names A list of component names.
function ENT:NeededComponents () return {} end

--- Begins a life again: its senses, path, climb, jumps and battery afresh, and its networked
--- properties at their defaults. Its body begins afresh too: it stands, its arousal and activity are
--- cleared, and its head drops every request to look and looks at nothing.
---@return nil
-- TF2's INextBot::Reset.
function ENT:Reset ()
	local state = self.state
	state.life = Life ()
	-- a life's locomotion and jumps, made again by its implementation
	state.loco = state.parts:Make (Components.LOCOMOTION, self)
	state.jumps = Jumps.New ()
	state.battery = NewBattery (self)
	self.vision:Reset ()
	self.body:Reset ()
	state.attention = Vision.Attending.New (self)
	self:SetupNWProps ()
end

--- Its battery (nextbot2.behavior.battery), made anew each life from `BatteryDefaults`.
---@return nextbot2.behavior.battery.Battery battery
function ENT:GetBattery () return self.state.battery end
--- Whether its battery is spent and not yet recovered. Then it walks, looks at its slowest, and
--- would rather retreat (its root's `ShouldRetreat`).
---@return boolean exhausted
function ENT:IsExhausted () return self.state.battery:Exhausted (CurTime ()) end

--- Draws an action's cost from its battery.
---@param cost string|number A `BatteryDefaults` name (`"SprintCost"`) or an amount.
---@param scale? number What the cost is multiplied by, 1 where it is nil.
---@return number spent What it spent.
function ENT:SpendBattery (cost, scale)
	local amount = type (cost) == "string" and self.BatteryDefaults [cost] or cost
	return self.state.battery:Draw (CurTime (), (amount or 0) * (scale or 1))
end

--- Gives charge back to its battery, for clever play.
---@param reward string|number A `BatteryDefaults` name (`"ManeuverReward"`) or an amount.
---@return nil
function ENT:RewardBattery (reward)
	local amount = type (reward) == "string" and self.BatteryDefaults [reward] or reward
	self.state.battery:Reward (CurTime (), amount or 0)
end

--- Whether it is alive.
---@return boolean alive
function ENT:IsAlive () return self.state.life.alive end
--- Whether it is dead, the opposite of `IsAlive`.
---@return boolean dead
function ENT:IsDead () return not self:IsAlive () end
--- Whether it is down: false here. A class with a downed state answers it.
---@return boolean down
function ENT:IsDown () return false end

--- The `NEXTBOT` hook, raised before the damage is taken. The base notices whoever did it at its next
--- look, wherever it stands, and turns its head to them at once. A class that overrides it calls it
--- through.
---@param dmg CTakeDamageInfo The damage.
---@return nil
function ENT:OnInjured (dmg)
	local attacker = dmg:GetAttacker ()
	if IsValid (attacker) and attacker ~= self then
		self.vision:Hurt (attacker)
		self:AttendAs ("hurt", attacker)
		self:Refocus ()
	end
end

--- The `NEXTBOT` hook for its death. The base ends its life, runs `OnNPCKilled` and the class's
--- `OnDeath`, then makes its body a ragdoll (`RagdollOnDeath`) or removes it once it has lingered
--- (`Linger`). A class overrides `OnDeath` instead.
---@param dmg CTakeDamageInfo The damage that killed it.
---@return nil
-- No coroutine to pause, as TF2 keeps none.
function ENT:OnKilled (dmg)
	local life = self.state.life
	if not life.alive then return end
	life.alive, life.linger = false, 0
	self.vision:Reset ()
	self.state.loco:EndClimb ()
	hook.Run ("OnNPCKilled", self, dmg:GetAttacker (), dmg:GetInflictor ())
	self:OnDeath (dmg)
	if self.NextBotDefaults.RagdollOnDeath then
		self:BecomeRagdoll (dmg)
		-- its ragdoll has its pose; until the engine removes it, it is drawn no more, nor what
		-- it holds, so its body does not stand a moment over its ragdoll
		self:SetNoDraw (true)
		for _, child in ipairs (self:GetChildren ()) do
			if IsValid (child) then child:SetNoDraw (true) end
		end
	else
		SafeRemoveEntityDelayed (self, life.linger)
	end
end

-- How often whether a player could see it is asked again.
local SHOWN_EVERY = 0.25

--- Whether a player could see it, that is, whether it is in some player's PVS, asked again four
--- times a second.
---@param now number The time, in seconds.
---@return boolean shown
function ENT:IsBodyShown (now)
	local shown = self.state.shown
	if now >= shown.next then
		shown.next, shown.seen = now + SHOWN_EVERY, false
		for _, ply in player.Iterator () do
			if ply:TestPVS (self) then
				shown.seen = true
				break
			end
		end
	end
	return shown.seen
end

--- Has its body stay at least so long once dead, where it does not become a ragdoll.
---@param seconds number How long, at least.
---@return nil
function ENT:Linger (seconds)
	local life = self.state.life
	life.linger = math.max (life.linger, seconds)
end

--- Has its body play a sequence once, from the start, as its last and nothing else: a canned death.
---@param sequence integer The sequence.
---@return number seconds The sequence's length.
function ENT:DeathSequence (sequence)
	self.state.life.deathSequence = sequence
	self:ResetSequence (sequence)
	self:SetCycle (0)
	self:SetPlaybackRate (1)
	return self:SequenceDuration (sequence)
end

--- Ends what its root and any legs it equipped hold, now, while it is whole, and takes it from the
--- live NPCs others' noises reach. A class that overrides it calls it through.
---@return nil
-- The engine's own end comes from its destructor, when an OnEnd could no longer use it.
function ENT:OnRemove ()
	NPCs:Remove (self)
	if self.state and self.state.debug then
		nextbot2.engine.End (self)
		nextbot2.engine.EndGroup (self)
	end
end

-------------------------------------------------------------------------------
-- The update: no coroutine. The engine's hooks update its components each tick, as TF2's
-- INextBot::Update does: Think its locomotion and senses, BodyUpdate its body, and its
-- intention its behaviour (the root, sv_main) and then any legs it equipped.

-- Only CLuaBehaviour calls these: on an NPC whose behaviour was refused and is about to go, and
-- each update on one whose class turned its behaviour off (ENT.NextBotFeatures), which drives it here: nothing.
--- Empty. GMod's behaviour calls it, only on an NPC whose behaviour was refused or whose class turned
--- its behaviour component off.
---@return nil
function ENT:BehaveStart () end
--- Empty. As `BehaveStart`: a class that turned its behaviour component off drives the NPC from here.
---@param interval number The time since the last update, in seconds.
---@return nil
function ENT:BehaveUpdate (interval) end

--- A hook for how fast the NPC wants to go now. The base's is `WalkSpeed`; a class weighs its own
--- state.
---@return number speed In units a second.
function ENT:GetDesiredSpeed () return self.LocomotionDefaults.WalkSpeed end

--- Updates its locomotion, vision and attention each tick while it is alive, and its body while a
--- player could see it. A class that overrides it calls it through.
---@return boolean true So the engine thinks again next tick.
function ENT:Think ()
	if not self.state then return end
	if self.DebugDrawPath then
		for _, held in ipairs (self:GetPaths ()) do held.path:Draw () end
	end
	if self:IsAlive () then
		local now = CurTime ()
		self.state.loco:Update (now)
		Vision.Pace (self, now)
		Vision.Pin (self)
		Vision.Drain (self)
		self.state.attention:Update (now)
	end
	-- its body every tick, as a player's animates, while a player could see it (IsBodyShown):
	-- its animation, its aim's pan (a tick's worth each) and its pose. Out of every view,
	-- the engine's BodyUpdate ticks it at the NextBot update's pace (nb_update_frequency, a
	-- tenth of a second); a tick at a game time it already ticked at does nothing.
	if self.body and self:IsBodyShown (CurTime ()) then self.body:Tick () end
	self:NextThink (CurTime ())
	return true
end

--- The engine's body update: it ticks its body.
---@return nil
function ENT:BodyUpdate ()
	if self.state and self.body then self.body:Tick () end
end

-------------------------------------------------------------------------------
-- Debugging: the generic debug layer's behavior view. What its root holds, as the engine holds
-- it, when it holds anything; else the class's own name for what it does (DebugBehavior).

--- What the debug layer shows of its behaviour: the stack its root holds, else the class's own name
--- for what it does (`DebugBehavior`).
---@return string class Its class name.
---@return table stack Its actions, `{ depth, name, short }`s, the root first.
function ENT:DebugStack ()
	local debug = self.state.debug
	if debug and #nextbot2.engine.Stack (self) > 1 then return debug:Stack () end
	local name = self.DebugBehavior or self:GetClass ()
	return self:GetClass (),
	{
		{
			depth = 0,
			name = name,
			short = name
		}
	}
end

--- Has the debug layer's log told each change to its stack.
---@param log table The log, which takes `Event (text)`.
---@return nil
function ENT:DebugWatch (log)
	local debug = self.state.debug
	if debug then debug:Watch (log) end
	self.DebugBehaviorLog = log
end

--- Reports one thing it did to a debug session tracing it (`nb2_track`, `nb2_watch`), by the hook
--- `NextBot2DebugStep`. It does nothing unless the NPC is traced, so a caller that words its detail
--- asks `self.DebugTraced` first.
---@param component string `"behavior"`, `"vision"`, `"locomotion"` or `"body"`.
---@param kind string The kind of step.
---@param detail? string What of it.
---@return nil
function ENT:DebugStep (component, kind, detail)
	if not self.DebugTraced then return end
	hook.Run ("NextBot2DebugStep", self, component, kind, detail)
end

--- Tells a watching log, and a session tracing it, that the class's own named behaviour changed.
---@param from? string The behaviour it leaves, or nil for none.
---@param to string The behaviour it takes.
---@return nil
function ENT:DebugBehaviorChanged (from, to)
	local log = self.DebugBehaviorLog
	if log and from ~= to then
		log:Event ((from or "(none)") .. " -> " .. to)
	end
	if self.DebugTraced and from ~= to then
		self:DebugStep ("behavior", "changes", (from or "(none)") .. " -> " .. to)
	end
end

--- Whether its root is still its behaviour: false once something reset its intention, which puts
--- GMod's own behaviour back.
---@return boolean adopted
function ENT:IsAdopted () return nextbot2.engine.IsNextBot2 (self) end

-------------------------------------------------------------------------------
-- The hooks' defaults, for a class that does not define one or calls this one through. The
-- ones with work of their own are their component's: ShouldClimb
-- (sv_jumps), OnSoundHeard (sv_vision), GetPathGenerator and GetLinkCost (sv_locomotion).

--- A hook, called once in `Initialize` after the NPC has its own copy of the profile
--- (`self.BodyDefaults` and the rest) and before anything is built from it. A class changes this one
--- NPC's values here: a model drawn at random, a pace varied. Empty by default.
---@return nil
function ENT:OnProfile () end
--- A hook: it settled on an enemy, having had none. Empty by default.
---@param enemy Entity The enemy.
---@return nil
function ENT:OnNewEnemy (enemy) end
--- A hook: its enemy changed. Empty by default.
---@param old Entity The enemy it had.
---@param new Entity The enemy it has now.
---@return nil
function ENT:OnEnemyChange (old, new) end
--- A hook: it lost its last enemy. Empty by default.
---@param enemy Entity The enemy it lost.
---@return nil
function ENT:OnLastEnemy (enemy) end
--- A hook: it caught sight of an entity. Empty by default.
---@param ent Entity What it saw.
---@return nil
function ENT:OnSpotted (ent) end
--- A hook: it lost sight of an entity. Empty by default.
---@param ent Entity What it lost sight of.
---@return nil
function ENT:OnLost (ent) end
--- A hook for the activity it plays now and its rate, in place of `GetDefaultAnimation`'s. Nil by
--- default.
---@return integer? act The activity, or nil for the default.
---@return number? rate Its playback rate.
function ENT:GetAnimation () return nil end
--- A hook: it died. Empty by default.
---@param dmg CTakeDamageInfo The damage that killed it.
---@return nil
function ENT:OnDeath (dmg) end
