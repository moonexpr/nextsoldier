-- nextbot_cscanner on the server (shared.lua says what it is): its locomotion and the port its
-- actions (behavior.lua) drive it by. The test subject of NextBot2's aerial locomotion and
-- routes.
--   its locomotion  ENT.NextBotOverrideComponents.locomotion, nextbot2.locomotion.flight: HL2's physics flyer,
--                   whole in the binary (nextbot2.engine.AdoptFlight), a physics box pushed toward
--                   the velocity it wants, at least HOVER_HEIGHT over the ground beneath its
--                   goal (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), held to FLY_SPEED (SCANNER_MAX_SPEED),
--                   facing its enemy, else whom it inspects. A binary that cannot adopt it has its
--                   spawn refused, saying why
--   its routes      over the map's air nodes (maps/graphs/<map>.ain, read once a map: the nodegraph
--                   feature's or a mapper's), by the links the tiny centred hull flies; straight at
--                   its goal where it can fly there, or where the map has none
--   whom            HL2's relationships (hl2_gamerules.cpp), set on its vision by class: it hates
--                   players, player allies (a GMod citizen), rebels, antlions, conscripts and
--                   vortigaunts, likes the Combine and is neutral to the rest; it looks for the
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

ENT.NextBotOverrideComponents =
{
	locomotion = { make = MakeLocomotion }
}

-------------------------------------------------------------------------------
-- The bot

function ENT:OnProfile ()
	local health = GetConVar ("sk_scanner_health")
	if health and health:GetInt () > 0 then self.NextBotDefaults.SpawnHealth = health:GetInt () end
end

function ENT:Initialize ()
	BaseClass.Initialize (self)
	-- refused by its base (no binary, or its flight): it is being removed
	if not (self.state and self.state.debug) then return end
	Scanner.PORT:Check (self)
end

function ENT:GetInitialAction () return Scanner.ScannerMonitor:New () end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

function ENT:Now () return CurTime () end
function ENT:Random () return math.random () end
function ENT:MaxHealth () return self:GetMaxHealth () end
function ENT:Position () return self:GetPos () end

-- How fast its physics box flies (GetCurrentVelocity's, as the flyer pushes it).
function ENT:Speed () return self:GetPhysicsObject ():GetVelocity ():Length () end

-- Degrees its facing is off the way to p, across the ground, either side.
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

-- Its sight, HL2's scanner's: CAI_Senses' look distance, a cone whose half's cosine is its
-- m_flFieldOfView (CNPC_BaseScanner::Spawn), and whom it sees fought at once, as HL2's NPCs do.
ENT.Vision =
{
	range       = 2048,
	fieldOfView = 2 * math.deg (math.acos (0.2)),
	reaction    = 0
}

-- It looks as often as its vision can, calm or not: HL2's looks every think, and a calm vision's
-- once a second lets an enemy glimpsed between two looks go by unfought.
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

function ENT:Think ()
	if self.vision then Relate (self, CurTime ()) end
	return BaseClass.Think (self)
end

function ENT:OnInjured (dmg)
	self.hurtAt = CurTime ()
	local attacker = dmg:GetAttacker ()
	self.hurtFrom = IsValid (attacker) and attacker ~= self and attacker:WorldSpaceCenter () or dmg:GetDamagePosition ()
	BaseClass.OnInjured (self, dmg)
end

function ENT:HurtSince (t) return self.hurtAt ~= nil and self.hurtAt > t end
function ENT:HurtFrom () return self.hurtFrom end

function ENT:Enemy ()
	local enemy = self.vision:Enemy ()
	if IsValid (enemy) and enemy:Health () > 0 then return enemy end
end

function ENT:EnemyPosition ()
	local enemy = self:Enemy ()
	return enemy and enemy:GetPos ()
end

-- Whom HL2's scanner inspects: a player or a passive citizen, alive and targetable.
local function Inspectable (ent)
	if not (ent:IsPlayer () or ent:IsNPC () and ent:Classify () == CLASS_CITIZEN_PASSIVE) then return false end
	return ent:Health () > 0 and not ent:IsFlagSet (FL_NOTARGET)
end

-- Whom it inspects, kept from when its actions looked (Inspect) until they let them go (Release),
-- wherever they go: its actions and its flight each ask.
function ENT:Target ()
	if IsValid (self.target) then return self.target end
end

function ENT:Inspect ()
	self.target = self:FindTarget ()
	return self:Target ()
end

function ENT:Release () self.target = nil end

-- The nearest it sees within INSPECT_RANGE, by its own eyes (HL2's FVisible: its vision keeps
-- only the hostile), that it does not like.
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

function ENT:TargetPosition ()
	local target = self:Target ()
	return target and target:EyePos ()
end

-- Nothing opaque between it and who (GatherConditions' MASK_BLOCKLOS trace before a photograph).
function ENT:CanSeeEntity (who) return self:Visible (who) end

-- Its enemy a player wearing the suit (IsEnemyPlayerInSuit), whom it attacks from nearer.
function ENT:EnemyInSuit ()
	local enemy = self:Enemy ()
	return enemy ~= nil and enemy:IsPlayer () and enemy:IsSuitEquipped ()
end

-- Its intention's answer: from the innermost action out.
function ENT:Ask (query) return nextbot2.engine.Query (self, query) end

-------------------------------------------------------------------------------
-- Where it flies: its locomotion's to keep

-- A spot on the nav mesh near it, or nil where there is none.
local PATROL_RADIUS = 768

function ENT:PatrolSpot ()
	local areas = navmesh.Find (self:GetPos (), PATROL_RADIUS, 512, 512)
	if #areas == 0 then return nil end
	return areas [math.random (#areas)]:GetRandomPoint ()
end

-- Its actions' orders (behavior.lua's port), given to its locomotion.
function ENT:FlyTo (p) self.state.loco:Cmd_FlyTo (p) end
function ENT:Hover () self.state.loco:Cmd_Hover () end

-------------------------------------------------------------------------------
-- Its flash

-- A player facing it, nothing opaque between, whited out by how squarely they face it.
function ENT:Blind (who)
	if not (IsValid (who) and who:IsPlayer ()) then return end
	local eyes = who:EyePos ()
	local facing = who:GetAimVector ():Dot ((self:GetPos () - eyes):GetNormalized ())
	if facing <= FLASH_FACING then return end
	local tr = util.TraceLine ({ start = self:GetPos (), endpos = eyes, mask = MASK_OPAQUE, filter = { self, who } })
	if tr.StartSolid or tr.Fraction < 1 then return end
	who:ScreenFade (SCREENFADE.IN, Color (255, 255, 255, FLASH_MAX * facing), FLASH_FADE, FLASH_HOLD)
end

function ENT:Photograph (who)
	self:EmitSound ("NPC_CScanner.TakePhoto")
	self:Blind (who)
end

function ENT:PreFlash ()
	local beeps = math.Round (Scanner.PRE_FLASH / PRE_FLASH_BEEP)
	self:EmitSound ("NPC_CScanner.TakePhoto")
	timer.Create ("nextbot_cscanner_preflash_" .. self:EntIndex (), PRE_FLASH_BEEP, beeps - 1, function ()
		if IsValid (self) then self:EmitSound ("NPC_CScanner.TakePhoto") end
	end)
end

function ENT:Flash (who)
	self:EmitSound ("NPC_CScanner.AttackFlash")
	self:Blind (who)
end

function ENT:OnDeath ()
	self:EmitSound ("NPC_CScanner.Die")
	local effect = EffectData ()
	effect:SetOrigin (self:GetPos ())
	util.Effect ("Explosion", effect)
end
