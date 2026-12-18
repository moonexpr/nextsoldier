-- The seam between a soldier's leggings (NextLegs: behavior.group_identity's orders,
-- behavior.gib_behaviors' actions) and the squad above them (nextsoldier.squad). The leggings know
-- their own orders (Muster, FallBack, Assault); a kind of order the squad adds registers here its
-- leggings' action, which they look up for a kind of their own they do not know. Any kind may
-- register its mission's rules: whether its squad awaits its leader's word (its members holding
-- their fire, nextsoldier.squad.behaviors.member) and whether it is under way. A kind's order is
-- the base's own Order, its places and steps its own.
local GroupIdentity
local error, pairs, tostring, setmetatable, getmetatable = error, pairs, tostring, setmetatable, getmetatable
local nextsoldier = nextsoldier
module ("nextsoldier.squad.orders")

local kinds = {}

--- Registers a kind of order: the leggings' action an order of it runs, and its mission's rules.
--- Registering a kind again replaces it. An entry without its kind raises an error, blamed on the
--- caller.
---@param entry table `{ kind, action?, awaiting?, underway? }`: the kind's name, the leggings' action
--- class an order of it runs, `awaiting (order)`, whether its squad awaits its leader's word, and
--- `underway (order)`, whether its mission is under way.
---@return nil
function Register (entry)
	if not entry.kind then error ("a squad order kind is registered by its kind", 2) end
	kinds [entry.kind] = { action = entry.action, awaiting = entry.awaiting, underway = entry.underway }
end

--- The leggings' action class an order of a kind runs. A kind with no action registered raises an
--- error, which is our bug.
---@param kind string The order's kind.
---@return table class The action class.
function Action (kind)
	local entry = kinds [kind]
	if not (entry and entry.action) then error ("no leggings' action for the order kind " .. tostring (kind), 2) end
	return entry.action
end

--- Whether an order's squad awaits its leader's word, its members holding their fire.
---@param order table|nil The order, or nil for none.
---@return boolean awaiting True where its kind's rule says so; false for no order, or a kind with no
--- such rule.
function Awaiting (order)
	local entry = order and kinds [order.kind]
	return entry ~= nil and entry.awaiting ~= nil and entry.awaiting (order) == true
end

--- Whether an order's mission is under way.
---@param order table|nil The order, or nil for none.
---@return boolean underway True where its kind's rule says so; false for no order, or a kind with no
--- such rule.
function Underway (order)
	local entry = order and kinds [order.kind]
	return entry ~= nil and entry.underway ~= nil and entry.underway (order) == true
end

-- The base's Order, as a muster's class extends it.
local function Base ()
	GroupIdentity = GroupIdentity or nextsoldier.behavior.group_identity
	return getmetatable (getmetatable (GroupIdentity.Muster ({ x = 0, y = 0, z = 0 })))
end

--- Makes a class of order on the leggings' own order class, for a kind the squad adds.
---@return table class The class, its `__index` itself.
function Kind ()
	local class = setmetatable ({}, Base ())
	class.__index = class
	return class
end

--- Makes an order of a class: a muster's at `fields.point` (its mode, size, losses, seats and
--- battery), with `fields` copied onto it.
---@param class table The class, as `Kind` makes it.
---@param fields table The order's fields, its squad's point at `point`.
---@return nextsoldier.behavior.group_identity.Order order The order.
function New (class, fields)
	GroupIdentity = GroupIdentity or nextsoldier.behavior.group_identity
	local order = GroupIdentity.Muster (fields.point)
	for key, value in pairs (fields) do order [key] = value end
	return setmetatable (order, class)
end
