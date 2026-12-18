-- What a soldier on NextSoldier needs of the mode hosting it over what any NextBot does
-- (nextbot2.host's NEXTBOT): the mode installs one host for both as it loads, before any actor
-- is made, and base_nextsoldier asks for this part (SOLDIER, below).
local Port = core.port
local Select = list.select
local NextBotHost = nextbot2.host
local Gaze = nextbot2.body.gaze
local nextbot2 = nextbot2
local error, ipairs, type, concat = error, ipairs, type, table.concat
-- the engine's, read as DEFAULT answers
local _G, math = _G, math
module ("nextsoldier.host")

--- What a soldier's host answers beyond NextBot2's `NEXTBOT`, each called as a method of the host.
--- A soldier in `NearestHealth` and `NearestAmmo` is what its tree was inserted with
--- (`engine.Insert`'s `me`: the actor itself unless the mode gave its own); the native
--- `TacticalMonitor` asks both of a soldier hurt or low on ammo and hands the place to its
--- config's `health.action (me, where)` or `ammo.action (me, where)`, as the host answered it.
---@class nextsoldier.host.SOLDIER
---@type nextsoldier.host.SOLDIER
---@field PlayerFactions fun(self, ply: Player): table The factions a player is in, a list.
---@field FactionEnemy fun(self, faction: string): string? The faction this one is hostile to on sight.
---@field GazeUpdate fun(self, ent: Entity, facing: number, fighting: boolean, hint: table?, team: number, urgent: boolean, enemy: Vector?): nil
--- Turns a soldier's head, on a client. `facing` is the yaw its body faces, `fighting` whether it
--- is in a fight, `hint` where its attention looks, `team` its team, `urgent` whether the head
--- snaps there in place of turning at its usual rate, and `enemy` where the one it fights is, or
--- nil.
---@field NearestHealth fun(self, soldier: table): table? Where the nearest health the soldier may
--- take is, or nil for none.
---@field NearestAmmo fun(self, soldier: table): table? Where the nearest ammo the soldier may take
--- is, or nil for none.
SOLDIER = Port.New ("NextSoldier host",
	{
		"PlayerFactions",
		"FactionEnemy",
		"GazeUpdate",
		"NearestHealth",
		"NearestAmmo"
	}
)

--- Both ports in one, `NEXTBOT`'s methods and `SOLDIER`'s, as a soldier's mode gives them.
---@class nextsoldier.host.PORT
---@type nextsoldier.host.PORT
---@field Movement fun(self): number, number A body's step height and jump height.
---@field PlayerFactions fun(self, ply: Player): table The factions a player is in, a list.
---@field FactionEnemy fun(self, faction: string): string? The faction this one is hostile to on sight.
---@field PathClearance fun(self, bot: Entity): table? The clearance a path is priced by, or nil where every area fits.
---@field PathDebug fun(self): table What records a watched path search.
---@field GazeUpdate fun(self, ent: Entity, facing: number, fighting: boolean, hint: table?, team: number, urgent: boolean, enemy: Vector?): nil
--- Turns a head, on a client.
---@field Marksmanship fun(self): table How an actor's eyes and hand follow a target.
---@field SolidMask fun(self): number What a body collides with on this map.
---@field TeamOf fun(self, ent: Entity): number The team an entity fights for.
---@field NearestHealth fun(self, soldier: table): table? Where the nearest health the soldier may
--- take is, or nil for none.
---@field NearestAmmo fun(self, soldier: table): table? Where the nearest ammo the soldier may take
--- is, or nil for none.
PORT = Port.New ("NextSoldier host",
	{
		"Movement",
		"PlayerFactions",
		"FactionEnemy",
		"PathClearance",
		"PathDebug",
		"GazeUpdate",
		"Marksmanship",
		"SolidMask",
		"TeamOf",
		"NearestHealth",
		"NearestAmmo"
	}
)

-- The methods of port that value does not answer.
local function Lacking (port, value)
	local lacking = {}
	for _, method in ipairs (port:Methods ()) do
		if type (value [method]) ~= "function" then lacking [#lacking + 1] = method end
	end
	return lacking
end

--- Installs a host as NextBot2's and, where it answers `SOLDIER` too, as a soldier's. A host
--- that answers `NEXTBOT` alone is a plain NextBot's, taken as one; a host that answers part of
--- `SOLDIER` is a soldier's missing the rest, and is refused naming what it lacks, leaving the
--- host before it installed.
---@param host table What answers `nextbot2.host.NEXTBOT`, and `SOLDIER` for a soldier's mode.
---@return table host The host, installed.
function Install (host)
	local lacking = Lacking (SOLDIER, host)
	if #lacking > 0 and #lacking < #SOLDIER:Methods () then
		error ("nextsoldier.host.Install: a soldier's host lacks " .. concat (lacking, ", "), 2)
	end
	NextBotHost.Install (host)
	soldier = #lacking == 0 and host or nil
	return host
end

--- The installed host as a soldier needs it. A host that answers `NEXTBOT` alone is refused here,
--- by an error naming what it lacks.
---@return table host The installed host, which answers `SOLDIER`.
function Soldier ()
	if soldier == nil then
		error ("the mode's host does not answer a soldier's port: it lacks " ..
			concat (Lacking (SOLDIER, NextBotHost.current or {}), ", "), 2)
	end
	return soldier
end

--- The host NextBot2 and NextSoldier run on when the mode hosting them installs none of its own. It
--- gives Garry's Mod's own answers, so a NextBot or a soldier works on any gamemode, and it answers all
--- eleven methods of `PORT`. The addon's autorun installs it before the gamemode loads, and a mode with a
--- host of its own installs that over it as it loads, before any entity reads it.
-- Wetsands' is sh_nextsoldier_host.lua, Club Random's core/sh_nextsoldier.lua.
---@class nextsoldier.host.DEFAULT
---@type nextsoldier.host.DEFAULT
DEFAULT = {}

-- GMod's player_default: a stair step, and how high a crouch jump reaches on the map's gravity
-- (its jump speed's apex, and the feet tucked by the standing hull over the crouching one).
local STEP_HEIGHT, JUMP_POWER, TUCKED, GRAVITY = 18, 200, 72 - 36, 600

--- How GMod's default player steps and jumps: a step of 18 units, and the height a crouch jump reaches
--- under the map's `sv_gravity`, a jump power of 200 with the 36 units the feet tuck.
---@return number stepHeight The height it steps up, 18.
---@return number jumpHeight The height it jumps, in units.
function DEFAULT:Movement ()
	local gravity = _G.GetConVar ("sv_gravity")
	gravity = gravity and gravity:GetFloat () or GRAVITY
	if gravity <= 0 then gravity = GRAVITY end
	return STEP_HEIGHT, JUMP_POWER * JUMP_POWER / (2 * gravity) + TUCKED
end

--- No factions for any player, so nobody is anybody's enemy on sight.
---@return table factions An empty list.
function DEFAULT:PlayerFactions () return {} end

--- No faction is hostile to another.
---@return nil
function DEFAULT:FactionEnemy () return nil end

--- No clearance, so every area and opening fits and a path is priced by its length alone.
---@return nil
function DEFAULT:PathClearance () return nil end

--- NextBot2's own debug layer, which records a watched actor's path searches for the `nb2_*` commands.
---@return table recorder `nextbot2.debug.model`.
function DEFAULT:PathDebug () return nextbot2.debug.model end

local NO_PEOPLE = {}

--- Turns a soldier's head toward its enemy in a fight, else to where its attention looks, else ahead.
--- The head turns at the gaze's rate, or snaps there when `urgent`, through the `head_yaw` and
--- `head_pitch` pose parameters. It runs on clients alone.
---@param ent Entity The soldier.
---@param facing number The yaw its body faces.
---@param fighting boolean Whether it is in a fight.
---@param hint table? Where its attention looks, or nil.
---@param team number Its team, which the default leaves unread.
---@param urgent boolean Whether the head snaps to its goal.
---@param enemy Vector? Where the one it fights is, or nil.
---@return nil
function DEFAULT:GazeUpdate (ent, facing, fighting, hint, team, urgent, enemy)
	local now = _G.CurTime ()
	local step = Gaze.Step (now - (ent.nb2GazeAt or now), urgent)
	local turned = math.NormalizeAngle (facing - (ent.nb2GazeFacing or facing))
	ent.nb2GazeAt, ent.nb2GazeFacing = now, facing
	local view = { fighting = fighting, enemy = enemy, eye = ent:EyePos (), facing = facing, hint = hint, people = NO_PEOPLE }
	local yaw, pitch = Gaze.Goal (view)
	ent.nb2HeadYaw = Gaze.Turn (ent.nb2HeadYaw or 0, yaw, step, turned)
	ent.nb2HeadPitch = Gaze.Approach (ent.nb2HeadPitch or 0, pitch, step)
	ent:SetPoseParameter ("head_yaw",   ent.nb2HeadYaw)
	ent:SetPoseParameter ("head_pitch", ent.nb2HeadPitch)
	ent:InvalidateBoneCache ()
end

-- TF2's normal difficulty.
local MARKSMANSHIP =
{
	track = { alpha = 0.5, beta = 0.2, gamma = 0.02 },
	pan = { frequency = 1.8, damping = 0.6, pursuit = 0.7 }
}

--- How an actor's eyes follow a moving target and its hand pans its aim, at TF2's normal difficulty:
--- `track = { alpha = 0.5, beta = 0.2, gamma = 0.02 }`, `pan = { frequency = 1.8, damping = 0.6,
--- pursuit = 0.7 }`.
---@return table marksmanship The same table at every call.
function DEFAULT:Marksmanship () return MARKSMANSHIP end

--- A body collides as an NPC does: NPC clips stop it, and player clips do not.
---@return number mask `MASK_NPCSOLID`.
function DEFAULT:SolidMask () return _G.MASK_NPCSOLID end

-- HL2's own pickups, which any GMod map may hold: the kits and vials that heal on touch (a wall
-- charger is used, not taken), and every ammo item.
local HEALTH_ITEMS = { "item_healthkit", "item_healthvial" }
local AMMO_ITEMS = { "item_ammo_*", "item_box_buckshot", "item_rpg_round" }

local function PlaceOf (item) return item:GetPos () end

-- Where the nearest entity of classes to from is, or nil for none on the map.
local function NearestOf (classes, from)
	local items = {}
	for _, class in ipairs (classes) do
		for _, item in ipairs (_G.ents.FindByClass (class)) do items [#items + 1] = item end
	end
	local item = Select.Nearest (items, from, PlaceOf)
	return item and item:GetPos () or nil
end

--- Where the nearest of HL2's health kits and vials is, in a straight line, whoever it is for. Plain
--- GMod keeps no team's items and no account of what a body can reach. A wall charger is used in
--- place, never taken, so it is none of them.
---@param soldier Entity The soldier asking, by its position.
---@return Vector? where The nearest one's position, or nil with none on the map.
function DEFAULT:NearestHealth (soldier) return NearestOf (HEALTH_ITEMS, soldier:GetPos ()) end

--- Where the nearest of HL2's ammo items is, in a straight line, whoever it is for: an `item_ammo_*`,
--- an `item_box_buckshot` or an `item_rpg_round`.
---@param soldier Entity The soldier asking, by its position.
---@return Vector? where The nearest one's position, or nil with none on the map.
function DEFAULT:NearestAmmo (soldier) return NearestOf (AMMO_ITEMS, soldier:GetPos ()) end

--- A player's team. Anything else is on none, so a vision hostile by teams sees no enemy in it.
---@param ent Entity The body asked about.
---@return number team The player's `Team ()`, or `TEAM_UNASSIGNED` for anything else.
function DEFAULT:TeamOf (ent)
	if ent:IsPlayer () then return ent:Team () end
	return _G.TEAM_UNASSIGNED
end
