-- NextSoldier's layer of nb2_debug, the server's half: it claims the first vacant addon slot of
-- nextbot2.debug.model, and while some player shows it, sends those players the squads its
-- soldiers make up (nextsoldier.squad.overlay's Squads) every SEND_INTERVAL. A soldier is an actor
-- NextBot2 runs whose legs take orders: a bot player whose input controller answers Enlistment (as
-- player_nextsoldier's does), its entry's soldier its legs' port; or an NPC, its port its enlistment's
-- soldier where it answers Enlistment, else itself where it answers LegsOrder.
local Debug = nextbot2.debug.model
local Overlay = nextsoldier.squad.overlay
local Wire = nextbot2.debug.wire

local EVENT = "nextsoldier_squads"
local SEND_INTERVAL = 0.5

-- The port a soldier's legs are told their order by, or nil: its enlistment's soldier, else an NPC
-- answering LegsOrder itself (as base_nextsoldier reads it), enlisted or not.
local function PortOf (bot)
	local entry
	if bot:IsPlayer () then
		local controller = nextbot2.player.InputController (bot)
		entry = controller and controller.Enlistment and controller:Enlistment (bot)
	elseif bot.Enlistment then
		entry = bot:Enlistment ()
	end
	local soldier = entry and entry.soldier
	if soldier and soldier.LegsOrder then return soldier end
	if not bot:IsPlayer () and bot.LegsOrder then return bot end
	return nil
end

local function Soldiers ()
	local soldiers = {}
	for _, bot in nextbot2.Iterator () do
		local me = IsValid (bot) and PortOf (bot)
		if me then soldiers [#soldiers + 1] = { me = me, at = bot:GetPos (), index = bot:EntIndex () } end
	end
	return soldiers
end

local nextSend = 0

local function Draw (viewers, now)
	if #viewers == 0 or now < nextSend then return end
	nextSend = now + SEND_INTERVAL
	Wire.Send (EVENT, { squads = Overlay.Squads (Soldiers ()) }, viewers)
end

local slot = Debug.FirstVacant ("addon", Overlay.HOLDER)
if slot then Debug.Claim (slot, Overlay.HOLDER, Overlay.LABEL, Draw) end
