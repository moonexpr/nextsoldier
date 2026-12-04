-- nextbot_cscanner on the server (shared.lua says what it is): its locomotion and the port its
-- actions (behavior.lua) drive it by. The test subject of NextBot2's aerial locomotion and
-- routes.
--   its locomotion  ENT.Components.locomotion, nextbot2.locomotion.flight: HL2's physics flyer,
--                   whole in the binary (nextbot2.engine.AdoptFlight), a physics box pushed toward
--                   the velocity it wants, HOVER_HEIGHT over the ground beneath its goal
--                   (SCANNER_NOSPOTLIGHT_FLY_HEIGHT), held to FLY_SPEED (SCANNER_MAX_SPEED),
--                   facing its enemy, else whom it inspects. A binary that cannot adopt it has its
--                   spawn refused, saying why
--   its routes      over the map's air nodes (maps/graphs/<map>.ain, read once a map: the nodegraph
--                   feature's or a mapper's), by the links the tiny centred hull flies; straight at
--                   its goal where it can fly there, or where the map has none
--   whom            HL2's relationships (hl2_gamerules.cpp): it hates players and rebels and is
--                   neutral to the rest; it inspects the nearest player or passive citizen it sees
--                   within INSPECT_RANGE that it neither likes nor fights
--                   (CNPC_CScanner::BestInspectTarget)
--   its flash       a photograph (NPC_CScanner.TakePhoto) or its attack's (NPC_CScanner.AttackFlash),
--                   each whiting out a player facing it in clear sight (CNPC_CScanner::BlindFlashTarget)
--   health          sk_scanner_health, as HL2 reads it
AddCSLuaFile ("cl_init.lua")
AddCSLuaFile ("shared.lua")
include ("shared.lua")
local Scanner = include ("behavior.lua")
DEFINE_BASECLASS ("base_nextbot2")

local Flight = nextbot2.locomotion.flight

local HULL_MINS, HULL_MAXS = ENT.HULL_MINS, ENT.HULL_MAXS
-- How high over the ground beneath its goal it hovers (and the least height it keeps:
-- MinGroundDist), and how fast it flies.
local HOVER_HEIGHT, FLY_SPEED = 72, 250
-- Whom it inspects: within SCANNER_CIT_INSPECT_FLY_DIST.
local INSPECT_RANGE = 1500
-- Its flash: how far off a player's eyes must face it (dot), how bright it whites them out at most
-- (SCANNER_FLASH_MAX_VALUE, scaled by that dot), for how long, and held how long.
local FLASH_FACING, FLASH_MAX, FLASH_FADE, FLASH_HOLD = 0.5, 240, 3, 0.5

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
			alarmed = Alarmed
		}
	)
end

ENT.Components =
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

function ENT:InitialAction () return Scanner.ScannerMonitor:New () end

-------------------------------------------------------------------------------
-- Whom it inspects and whom it fights

function ENT:Now () return CurTime () end
function ENT:Random () return math.random () end
function ENT:MaxHealth () return self:GetMaxHealth () end
function ENT:Position () return self:GetPos () end

-- HL2's: CLASS_SCANNER hates CLASS_PLAYER and CLASS_CITIZEN_REBEL and is neutral to the rest
-- (players ignored while ai_ignoreplayers is on).
function ENT:Disposition (other)
	if other:IsPlayer () then
		if GetConVar ("ai_ignoreplayers"):GetBool () then return D_NU, 0 end
		return D_HT, 0
	end
	if other:IsNPC () and other:Classify () == CLASS_CITIZEN_REBEL then return D_HT, 0 end
	return D_NU, 0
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
	return enemy and enemy:WorldSpaceCenter ()
end

-- Whom HL2's scanner inspects: a player or a passive citizen, alive, targetable and in sight.
local function Inspectable (ent)
	if not (ent:IsPlayer () or ent:IsNPC () and ent:Classify () == CLASS_CITIZEN_PASSIVE) then return false end
	return ent:Health () > 0 and not ent:IsFlagSet (FL_NOTARGET)
end

-- The nearest it sees within INSPECT_RANGE, by its eyes, that it neither likes nor fights: found
-- once a tick, which its actions and its flight each ask.
function ENT:Target ()
	local now = CurTime ()
	if self.targetAt ~= now then self.target, self.targetAt = self:FindTarget (), now end
	if IsValid (self.target) then return self.target end
end

function ENT:FindTarget ()
	local here = self:WorldSpaceCenter ()
	local best, bestDistance = nil, INSPECT_RANGE * INSPECT_RANGE
	for _, ent in ipairs (ents.FindInSphere (here, INSPECT_RANGE)) do
		if ent ~= self and Inspectable (ent) and self.vision:Visible (ent) and self:Disposition (ent) == D_NU then
			local distance = here:DistToSqr (ent:EyePos ())
			if distance < bestDistance then best, bestDistance = ent, distance end
		end
	end
	return best
end

function ENT:TargetPosition ()
	local target = self:Target ()
	return target and target:WorldSpaceCenter ()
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
