-- A map's teleporters as a walker meets them: a trigger_teleport is a box that sends whoever
-- walks into it to the point its target names (an info_teleport_destination, or any entity).
-- Links reads them as links a route may take: its entry the middle of the box's floor, marked
-- `teleport` (nextsoldier.locomotion.route_walk walks into it and goes on from the exit), its
-- exit the point it sends to. One disabled, or naming no point, sends no one and is left out.
--
-- The entities are the caller's to read (nextsoldier/sh_init.lua reads GMod's):
--   triggers: a list of { mins, maxs (its box in the world), target (the name of where it
--     sends), disabled }
--   at(name) -> the point an entity of that name stands at, or nil
local ipairs = ipairs
module ("nextsoldier.world.teleports")

-- The teleporters a route may take: a list of { mins, maxs, entry, exit }.
function Links (triggers, at)
	local links = {}
	for _, trigger in ipairs (triggers) do
		local exit = not trigger.disabled and trigger.target and at (trigger.target)
		if exit then
			local mins, maxs = trigger.mins, trigger.maxs
			links [#links + 1] =
			{
				mins = mins,
				maxs = maxs,
				entry = { x = (mins.x + maxs.x) / 2, y = (mins.y + maxs.y) / 2, z = mins.z, teleport = true },
				exit = exit
			}
		end
	end
	return links
end
