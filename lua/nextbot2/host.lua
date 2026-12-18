-- What a NextBot on base_nextbot2 needs of the mode hosting it, which NextBot2 does not read
-- for itself: the mode installs a host as it loads, before any actor is made. A soldier's mode
-- answers more (nextsoldier.host's SOLDIER); a host for plain NextBots answers this alone.
local Port = core.port
module ("nextbot2.host")

--- The port a host is held to: a `core.port`, foundation's interface, naming the six methods every
--- host answers.
---@class nextbot2.host.NEXTBOT
---@type nextbot2.host.NEXTBOT
---@field Movement fun(self): stepHeight: number, jumpHeight: number How a body steps and jumps: the
--- height it steps up and the height it jumps, in units.
---@field PathClearance fun(self, bot: Entity): clearance: userdata|nil The clearance of `bot`'s hull that
--- a path is priced by, whether the body fits each area and opening, as
--- `nextbot2.locomotion.clearance.OfBody` makes it under the mode's mask; nil where every one fits. The
--- mode says when what stands on the mesh changes, through `ForgetVerdicts`.
---@field PathDebug fun(self): recorder: table What records a watched path search: an object answering
--- `NewCostRecorder ()` and `NewPathReport (report)`. `nextbot2.debug.model` is NextBot2's own, for a
--- host that shows the `nb2_*` debug layer.
---@field Marksmanship fun(self): marksmanship: table How an actor's eyes read where an enemy is going,
--- and how a bot player's hand pans its aim onto it: `{ track = { alpha, beta, gamma }, pan = {
--- frequency, damping, pursuit } }`.
---@field SolidMask fun(self): mask: number What a body collides with on this map, a contents mask
--- with the player's clips or without them.
---@field TeamOf fun(self, ent: Entity): team: number The team `ent` fights for, as
--- `CBaseEntity::GetTeamNumber` gives it. A vision hostile by teams treats bodies of different game
--- teams as enemies.
NEXTBOT = Port.New ("NextBot host", { "Movement", "PathClearance", "PathDebug", "Marksmanship", "SolidMask", "TeamOf" })

--- Installs a host as the current host, in place of any installed before. A host that lacks a method
--- of `NEXTBOT` is refused with an error naming each one it lacks.
---@param host table The host, which answers every method of `NEXTBOT`.
---@return table host The host, as installed.
function Install (host)
	--- The installed host, nil until a host is installed. NextBot2 reads it whenever it needs an
	--- answer only the mode can give.
	---@type nextbot2.host.NEXTBOT|nil
	current = NEXTBOT:Check (host)
	return current
end
