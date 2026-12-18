-- nextbot_cscanner on the server (shared.lua says what it is): its locomotion and the port its
-- actions (behavior.lua) drive it by. The test subject of NextBot2's aerial locomotion and
-- routes.
--   its locomotion  ENT.NextBotOverrideComponents.locomotion, nextbot2.locomotion.flight: HL2's physics flyer,
--                   whole in the binary (nextbot2.engine.SetupFlight), a physics box pushed toward
--                   the velocity it wants, at least HOVER_HEIGHT over the ground beneath its
--                   goal (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), held to FLY_SPEED (SCANNER_MAX_SPEED),
--                   facing its enemy, else whom it inspects. A binary that cannot adopt it has its
--                   spawn refused, saying why
--   its routes      over the map's air nodes (maps/graphs/<map>.ain, read once a map: the nodegraph
--                   feature's or a mapper's), by the links the tiny centred hull flies; straight at
--                   its goal where it can fly there, or where the map has none
--   whom            HL2's relationships (hl2_gamerules.cpp), set on its vision by class: it hates
--                   players, player allies (a GMod citizen), rebels, antlions, conscripts,
--                   vortigaunts and hacked rollermines, likes the Combine and is neutral to the
--                   rest, and to every player while ai_ignoreplayers is on; it looks for the
--                   nearest player or passive citizen in its own sight within INSPECT_RANGE that it
--                   does not like (CNPC_CScanner::BestInspectTarget, IsValidInspectTarget) and
--                   keeps them until its actions let them go (SetInspectTargetToEnt)
--   its sight       HL2's scanner's (ENT.Vision): 2048 units, a cone of 157 degrees, whom it sees
--                   fought at once, looking as often as its vision can
--   its flash       a photograph (NPC_CScanner.TakePhoto) or its attack's (NPC_CScanner.AttackFlash),
--                   each whiting out a player facing it in clear sight (CNPC_CScanner::BlindFlashTarget);
--                   its attack's red warning first, beeping each PRE_FLASH_BEEP (AttackPreFlash, run
--                   each think of TASK_CSCANNER_ATTACK_PRE_FLASH)
--   health          sk_scanner_health, as HL2 reads it
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
include ("shared.lua")
local Scanner = include ("behavior.lua")
DEFINE_BASECLASS ("base_nextbot2")

local Flight = nextbot2.locomotion.flight

local HULL_MINS, HULL_MAXS = ENT.HULL_MINS, ENT.HULL_MAXS
-- The least height over the ground beneath its goal it flies at (MinGroundDist), and how fast
-- it flies.
local HOVER_HEIGHT, FLY_SPEED = 72, 250
-- Its motor (CNPC_BaseScanner::ClampMotorForces): each axis of its push held to MOTOR_FORCE, its
-- yaw to its head's turn rate, by whom it faces (GetHeadTurnRate: CNPC_CScanner's).
local MOTOR_FORCE = 500
local HEAD_TURN = { calm = 350, inspecting = 500, alarmed = 800 }
-- How often whom it hates is set on its vision again: a player joining, a rebel spawned or
-- ai_ignoreplayers turned is taken up within it.
local RELATE_INTERVAL = 1
-- Whom it inspects: within SCANNER_CIT_INSPECT_FLY_DIST.
local INSPECT_RANGE = 1500
-- Its flash: how far off a player's eyes must face it (dot), how bright it whites them out at most
-- (SCANNER_FLASH_MAX_VALUE, scaled by that dot), for how long, and held how long.
local FLASH_FACING, FLASH_MAX, FLASH_FADE, FLASH_HOLD = 0.5, 240, 3, 0.5
-- Its red warning: a beep a think (CAI_BaseNPC's 0.1), for its actions' PRE_FLASH.
local PRE_FLASH_BEEP = 0.1

-------------------------------------------------------------------------------
-- Its locomotion: NextBot2's physics flyer, by its measures

-- Where it faces when the engine says nothing: its enemy, else whom it inspects.
local function Look (bot)
	local facing = bot:Enemy () or bot:Target ()
	return facing and facing:GetPos ()
end

local function Alarmed (bot) return bot:Enemy () ~= nil end

local function MakeLocomotion (bot)
	return Flight.New (
		bot,
		{
			speed   = FLY_SPEED,
			hover   = HOVER_HEIGHT,
			mins    = HULL_MINS,
			maxs    = HULL_MAXS,
			hull    = HULL_TINY_CENTERED,
			random  = math.random,
			look    = Look,
			alarmed = Alarmed,
			force   = MOTOR_FORCE,
			turn    = HEAD_TURN
		}
	)
end

--- Its own locomotion in place of the base's: NextBot2's physics flyer (`nextbot2.locomotion.flight`),
--- by HL2's scanner's measures.
---@type table
ENT.NextBotOverrideComponents =
{
	locomotion = { make = MakeLocomotion }
}

-------------------------------------------------------------------------------
-- The NPC

--- Sets its spawn health from the server's `sk_scanner_health`, as HL2 reads it, where that is above
--- 0.
---@return nil
function ENT:OnProfile ()
	local health = GetConVar ("sk_scanner_health")
	if health and health:GetInt () > 0 then self.NextBotDefaults.SpawnHealth = health:GetInt () end
end

--- Initializes it as its base does, then holds it to the port its actions drive it by. A scanner its
--- base refused, for want of the binary or of its flight, is left to be removed.
---@return nil
function ENT:Initialize ()
	BaseClass.Initialize (self)
	-- refused by its base (no binary, or its flight): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check (self)
end

--- Its first action: its monitor, over a patrol.
---@return nextbot2.behavior.action.Action action The `ScannerMonitor`.
function ENT:GetInitialAction () return Scanner.ScannerMonitor:New () end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

--- The time.
---@return number now `CurTime ()`.
function ENT:Now () return CurTime () end
--- A random draw.
---@return number draw A number from 0 to 1.
function ENT:Random () return math.random () end
--- Its full health.
---@return number health Its maximum health.
function ENT:MaxHealth () return self:GetMaxHealth () end
--- Where it is.
---@return Vector position Its position.
function ENT:Position () return self:GetPos () end

--- How fast its physics box flies, as the flyer pushes it.
---@return number speed Its speed, in units a second.
-- GetCurrentVelocity's.
function ENT:Speed () return self:GetPhysicsObject ():GetVelocity ():Length () end

--- How far its facing is off the way to a point, across the ground, to either side.
---@param p Vector The point.
---@return number degrees The angle, from 0 to 180.
function ENT:YawTo (p)
	local here = self:GetPos ()
	local way = math.deg (math.atan2 (p.y - here.y, p.x - here.x))
	local off = (way - self:GetAngles ().y) % 360
	return off > 180 and 360 - off or off
end

-- HL2's (hl2_gamerules.cpp, InitDefaultAIRelationships): whom CLASS_SCANNER hates and likes, by
-- class; neutral to the rest. A citizen in GMod is CLASS_PLAYER_ALLY (CNPC_Citizen::Classify),
-- so hated, but under the map's citizens_passive.
local REGARD =
{
	[CLASS_PLAYER_ALLY]       = D_HT,
	[CLASS_PLAYER_ALLY_VITAL] = D_HT,
	[CLASS_CITIZEN_REBEL]     = D_HT,
	[CLASS_ANTLION]           = D_HT,
	[CLASS_CONSCRIPT]         = D_HT,
	[CLASS_VORTIGAUNT]        = D_HT,
	[CLASS_HACKED_ROLLERMINE] = D_HT,
	[CLASS_COMBINE]           = D_LI,
	[CLASS_COMBINE_GUNSHIP]   = D_LI,
	[CLASS_COMBINE_HUNTER]    = D_LI,
	[CLASS_MANHACK]           = D_LI,
	[CLASS_METROPOLICE]       = D_LI,
	[CLASS_MILITARY]          = D_LI,
	[CLASS_SCANNER]           = D_LI,
	[CLASS_STALKER]           = D_LI,
	[CLASS_PROTOSNIPER]       = D_LI
}

-- A player hated (ignored while ai_ignoreplayers is on); an NPC by its class.
local function Regard (other)
	if other:IsPlayer () then
		if GetConVar ("ai_ignoreplayers"):GetBool () then return D_NU end
		return D_HT
	end
	return other:IsNPC () and REGARD [other:Classify ()] or D_NU
end

--- Its vision, HL2's scanner's: it sees 2048 units in a cone of about 157 degrees, and fights whom it
--- sees at once, as HL2's NPCs do.
---@type table
-- CAI_Senses' look distance, and a cone whose half's cosine is its m_flFieldOfView
-- (CNPC_BaseScanner::Spawn).
ENT.Vision =
{
	range       = 2048,
	fieldOfView = 2 * math.deg (math.acos (0.2)),
	reaction    = 0
}

--- What its looks' interval is made of, set so that it looks as often as its vision can, calm or
--- not. A calm vision's look once a second would let an enemy glimpsed between two looks go by
--- unfought.
---@param now number The time, in seconds.
---@return number hurry 1, as if it were always in a hurry.
---@return number stress 0.
---@return number adherence 1, full.
-- HL2's scanner looks every think.
function ENT:ShouldWorry (now) return 1, 0, 1 end

-- Its vision (CLuaNextBotVision) never calls into Lua: whom it hates is its relations', so HL2's
-- classes are set on it, each player's and NPC's, every RELATE_INTERVAL as it thinks.
-- Its GetDisposition is its base's, the vision's answer.
local function Relate (bot, now)
	if bot.relatedAt and now < bot.relatedAt + RELATE_INTERVAL then return end
	bot.relatedAt = now
	for _, ply in player.Iterator () do bot.vision:SetRelation (ply, Regard (ply), 0) end
	for _, npc in ipairs (ents.FindByClass ("npc_*")) do bot.vision:SetRelation (npc, Regard (npc), 0) end
end

--- Sets HL2's class relationships on its vision once a second, for each player and NPC, then thinks
--- as its base does. Its vision never calls into Lua, so whom it hates is set on it this way.
---@return boolean? think What its base's `Think` returns.
function ENT:Think ()
	if self.vision then Relate (self, CurTime ()) end
	return BaseClass.Think (self)
end

--- Remembers when it was hurt and where from, the attacker's centre or else where the damage struck,
--- then is hurt as its base is.
---@param dmg CTakeDamageInfo The damage.
---@return nil
function ENT:OnInjured (dmg)
	self.hurtAt = CurTime ()
	local attacker = dmg:GetAttacker ()
	self.hurtFrom = IsValid (attacker) and attacker ~= self and attacker:WorldSpaceCenter () or dmg:GetDamagePosition ()
	BaseClass.OnInjured (self, dmg)
end

--- Whether it was hurt since a time.
---@param t number The time, in seconds.
---@return boolean hurt True where it was hurt after `t`.
function ENT:HurtSince (t) return self.hurtAt ~= nil and self.hurtAt > t end
--- Where its last hurt came from.
---@return Vector? from The point, or nil where it was never hurt.
function ENT:HurtFrom () return self.hurtFrom end

--- Whom it fights: its vision's enemy, while alive.
---@return Entity? enemy The enemy, or nil for none.
function ENT:Enemy ()
	local enemy = self.vision:Enemy ()
	if IsValid (enemy) and enemy:Health () > 0 then return enemy end
end

--- Where its enemy is.
---@return Vector? position The enemy's position, or nil for no enemy.
function ENT:EnemyPosition ()
	local enemy = self:Enemy ()
	return enemy and enemy:GetPos ()
end

-- Whom HL2's scanner inspects: a player or a passive citizen, alive and targetable.
local function Inspectable (ent)
	if not (ent:IsPlayer () or ent:IsNPC () and ent:Classify () == CLASS_CITIZEN_PASSIVE) then return false end
	return ent:Health () > 0 and not ent:IsFlagSet (FL_NOTARGET)
end

--- Whom it inspects, kept from when its actions looked (`Inspect`) until they let them go (`Release`),
--- wherever they go. Its actions and its flight each ask.
---@return Entity? target The one it inspects, or nil for none.
function ENT:Target ()
	if IsValid (self.target) then return self.target end
end

--- Looks for someone to inspect, as `FindTarget` does, and keeps them.
---@return Entity? target The one it now inspects, or nil where there is no one.
function ENT:Inspect ()
	self.target = self:FindTarget ()
	return self:Target ()
end

--- Lets go of whom it inspects.
---@return nil
function ENT:Release () self.target = nil end

--- The nearest one it sees within 1500 units that it does not like: a player or a passive citizen,
--- alive and targetable. It looks by its own eyes, as its vision keeps only the hostile.
---@return Entity? target The one found, or nil for none.
-- HL2's BestInspectTarget, by FVisible; INSPECT_RANGE is SCANNER_CIT_INSPECT_FLY_DIST.
function ENT:FindTarget ()
	local here = self:WorldSpaceCenter ()
	local best, bestDistance = nil, INSPECT_RANGE * INSPECT_RANGE
	for _, ent in ipairs (ents.FindInSphere (here, INSPECT_RANGE)) do
		if ent ~= self and Inspectable (ent) and Regard (ent) ~= D_LI and self:Visible (ent) then
			local distance = here:DistToSqr (ent:EyePos ())
			if distance < bestDistance then best, bestDistance = ent, distance end
		end
	end
	return best
end

--- Where the one it inspects is.
---@return Vector? position Their eyes' position, or nil for no one.
function ENT:TargetPosition ()
	local target = self:Target ()
	return target and target:EyePos ()
end

--- Whether nothing opaque lies between it and someone. It replaces the base's method of the same name,
--- which asks the vision's memory, with a trace.
---@param who Entity The one looked at.
---@return boolean visible True where the line is clear.
-- GatherConditions' MASK_BLOCKLOS trace before a photograph.
function ENT:CanSeeEntity (who) return self:Visible (who) end

--- Whether its enemy is a player wearing the HEV suit, whom it attacks from nearer.
---@return boolean suit True for such an enemy.
-- IsEnemyPlayerInSuit.
function ENT:EnemyInSuit ()
	local enemy = self:Enemy ()
	return enemy ~= nil and enemy:IsPlayer () and enemy:IsSuitEquipped ()
end

--- Its behaviour's answer to a query, from the innermost action out, through `nextbot2.engine.Query`.
---@param query string The query.
---@return any answer The first answer, whatever its hook returns: `ANSWER_YES` or `ANSWER_NO` for the
--- scanner's own `Should...` queries. It is nil where no action answers, as a hook returning nil or
--- `ANSWER_UNDEFINED` gives no answer.
function ENT:Ask (query) return nextbot2.engine.Query (self, query) end

-------------------------------------------------------------------------------
-- Where it flies: its locomotion's to keep

-- A spot on the nav mesh near it, or nil where there is none.
local PATROL_RADIUS = 768

--- A random spot on the nav mesh within 768 units of it, for its patrol.
---@return Vector? spot The spot, or nil where no area is near.
function ENT:PatrolSpot ()
	local areas = navmesh.Find (self:GetPos (), PATROL_RADIUS, 512, 512)
	if #areas == 0 then return nil end
	return areas [math.random (#areas)]:GetRandomPoint ()
end

-- Its actions' orders (behavior.lua's port), given to its locomotion.
--- Orders its locomotion to fly to a point.
---@param p Vector The point.
---@return nil
function ENT:FlyTo (p) self.state.loco:Cmd_FlyTo (p) end
--- Orders its locomotion to hold where it is.
---@return nil
function ENT:Hover () self.state.loco:Cmd_Hover () end

-------------------------------------------------------------------------------
-- Its flash

--- Whites out a player facing it with nothing opaque between, by how squarely they face it. Anyone
--- else, or a player facing away or hidden from it, is left alone.
---@param who Entity The one flashed.
---@return nil
-- CNPC_CScanner::BlindFlashTarget.
function ENT:Blind (who)
	if not (IsValid (who) and who:IsPlayer ()) then return end
	local eyes = who:EyePos ()
	local facing = who:GetAimVector ():Dot ((self:GetPos () - eyes):GetNormalized ())
	if facing <= FLASH_FACING then return end
	local tr = util.TraceLine ({ start = self:GetPos (), endpos = eyes, mask = MASK_OPAQUE, filter = { self, who } })
	if tr.StartSolid or tr.Fraction < 1 then return end
	who:ScreenFade (SCREENFADE.IN, Color (255, 255, 255, FLASH_MAX * facing), FLASH_FADE, FLASH_HOLD)
end

--- Takes a photograph: its sound, and its flash at someone.
---@param who Entity The one photographed.
---@return nil
-- NPC_CScanner.TakePhoto.
function ENT:Photograph (who)
	self:EmitSound ("NPC_CScanner.TakePhoto")
	self:Blind (who)
end

--- Its attack's red warning: a beep every tenth of a second for as long as its actions' warning lasts.
---@return nil
-- AttackPreFlash, run each think of TASK_CSCANNER_ATTACK_PRE_FLASH.
function ENT:PreFlash ()
	local beeps = math.Round (Scanner.PRE_FLASH / PRE_FLASH_BEEP)
	self:EmitSound ("NPC_CScanner.TakePhoto")
	timer.Create ("nextbot_cscanner_preflash_" .. self:EntIndex (), PRE_FLASH_BEEP, beeps - 1, function ()
		if IsValid (self) then self:EmitSound ("NPC_CScanner.TakePhoto") end
	end)
end

--- Its attack's flash at someone: its sound, and its flash.
---@param who Entity The one flashed.
---@return nil
-- NPC_CScanner.AttackFlash.
function ENT:Flash (who)
	self:EmitSound ("NPC_CScanner.AttackFlash")
	self:Blind (who)
end

--- It bursts, with HL2's scanner's death sound and an explosion.
---@return nil
-- HL2's scanner dive-bombs and breaks into gibs.
function ENT:OnDeath ()
	self:EmitSound ("NPC_CScanner.Die")
	local effect = EffectData ()
	effect:SetOrigin (self:GetPos ())
	util.Effect ("Explosion", effect)
end
