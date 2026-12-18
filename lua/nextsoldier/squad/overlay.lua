-- NextSoldier's layer of nb2_debug (nextbot2.debug.model's custom slots): what it draws of the
-- squads its soldiers make up, decided here so its view only draws. A squad is the soldiers that
-- share an order (their legs' LegsOrder: nextsoldier.behavior.group_identity's, or a kind
-- nextsoldier.squad.orders registered); it is drawn as its leader, its order's kind and point,
-- its legs' mode and its members. NextSoldier claims the first vacant addon slot with it as it
-- loads: squad/sv_overlay.lua sends a viewer the squads, squad/cl_overlay.lua draws them. Both
-- realms load this file, which reads the soldier's modules only when Squads is called, on the
-- server.
local ipairs, format = ipairs, string.format
local nextsoldier = nextsoldier
module ("nextsoldier.squad.overlay")

--- The holder NextSoldier claims its slot as.
HOLDER = "nextsoldier"

--- What the `nb2_debug` command's help shows for NextSoldier's slot.
LABEL = "NextSoldier's squads: each leader, its order and its legs' mode"

--- Each squad the soldiers make up, in the order its first member comes. A soldier with no
--- order is in none; a leader not among the soldiers given is not drawn.
---@param soldiers table `{ me, at, index }`s: each soldier's legs' port (answering `LegsOrder`), where it stands, and its entity index.
---@return table squads `{ kind, mode, point, leader, leaderAt, members, lines }`s: its order's kind, its legs' mode by name, its order's point, its leader's index and where it stands (nil for none), its members (`{ index, at, leads }`s) and the lines its label shows.
function Squads (soldiers)
	local MODE = nextsoldier.behavior.group_identity.MODE
	local squads, byOrder = {}, {}
	for _, soldier in ipairs (soldiers) do
		local order = soldier.me:LegsOrder ()
		if order then
			local squad = byOrder [order]
			if not squad then
				squad =
				{
					kind = order.kind,
					mode = MODE [order.mode],
					point = order.point,
					members = {},
					lost = order.lost or 0
				}
				byOrder [order] = squad
				squads [#squads + 1] = squad
			end
			local leads = order.leader ~= nil and order.leader == soldier.me
			if leads then squad.leader, squad.leaderAt = soldier.index, soldier.at end
			squad.members [#squad.members + 1] = { index = soldier.index, at = soldier.at, leads = leads }
		end
	end
	for _, squad in ipairs (squads) do
		squad.lines = { format ("%s: %s", squad.kind, squad.mode), format ("%d members, %d lost", #squad.members, squad.lost) }
		squad.lost = nil
	end
	return squads
end
