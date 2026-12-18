-- A path walker: a strategy's model (a path strategy's WalkerModel(limits, bot):
-- nextsoldier.locomotion.path_ground says what one is) as a pricer of
-- NextBot2's paths. On a server the binary holds the walker (gmsv_nextsoldier's
-- nextsoldier.engine.CreatePathWalker registers it with NextBot2's path pricers and gives back
-- its handle), and NextBot2's search calls it once a link, native to native: no Lua prices a
-- link. This file is its Lua twin, which NextBot2's PricedInLua prices by (the debugger's
-- recorded costs, and a harness without the binary), operation for operation.
local band = bit.band
local cos = math.cos
local error = error
local floor = math.floor
local pairs = pairs
local tostring = tostring
local type = type
local NextSoldier = nextsoldier
module ("nextsoldier.locomotion.path_walker")

--- The cost of a step the walker cannot take.
IMPASSABLE = -1

-- nav.h's NavAttributeType
local NAV_MESH_CROUCH = 0x00000001
local NAV_MESH_JUMP = 0x00000002

-- TEAM_UNASSIGNED: an area in no spawn room.
local NO_ROOM = 0

-- CZombiePathCost's spread: each actor favours different areas, the same ones for ROUTE_PERIOD
-- seconds.
local ROUTE_PERIOD = 10
local PREFERENCE_SPREAD = 50

--- Makes a walker model from a walker's limits, with a strategy's fields set over them.
---@param limits table The walker's body: `stepHeight`, `jumpHeight` and `deathDropHeight`, and
--- whether it `crouches` and climbs `ladders`.
---@param fields table The strategy's own fields, each set on the model as given.
---@return table model The walker model.
function LimitsModel (limits, fields)
	local model =
	{
		stepHeight = limits.stepHeight,
		jumpHeight = limits.jumpHeight,
		deathDropHeight = limits.deathDropHeight,
		crouches = limits.crouches == true,
		ladders = limits.ladders == true
	}
	for key, value in pairs (fields) do model [key] = value end
	return model
end

local function RequireNumber (model, name, level)
	local value = model [name]
	if type (value) ~= "number" then error ("a walker model needs a number " .. name, level) end
	return value
end

local function AllowNumber (model, name, level)
	local value = model [name]
	if value ~= nil and type (value) ~= "number" then
		error ("a walker model's " .. name .. " is a number when given, not " .. tostring (value), level)
	end
	return value
end

-- The model's fields a price reads, refused whole where one is malformed, as the binary's
-- walker refuses it. level: whose mistake it is, as error counts.
local function CheckModel (model, level)
	level = level + 1
	if type (model) ~= "table" then error ("a walker model is a table", level) end
	RequireNumber (model, "stepHeight",      level)
	RequireNumber (model, "jumpHeight",      level)
	RequireNumber (model, "deathDropHeight", level)
	local added, scaled = AllowNumber (model, "jumpAdded", level), AllowNumber (model, "jumpScaled", level)
	if (added == nil) == (scaled == nil) then error ("a walker model has one of jumpAdded and jumpScaled", level) end
	if model.rooms then AllowNumber (model, "team", level) end
	if model.scatter then
		RequireNumber (model, "entIndex", level)
		RequireNumber (model, "now",      level)
	end
	AllowNumber (model, "lanePenalty", level)
	if model.penalized ~= nil and type (model.penalized) ~= "table" then
		error ("a walker model's penalized is a table when given, not " .. tostring (model.penalized), level)
	end
end

local function IsUncrossable (model, attributes)
	if band (attributes, NAV_MESH_CROUCH) ~= 0 and not model.crouches then return true end
	return band (attributes, NAV_MESH_JUMP) ~= 0 and model.jumpHeight <= model.stepHeight
end

local function AreaWeight (model, areaId)
	if not model.scatter then return 1 end
	local timeMod = floor (model.now / ROUTE_PERIOD) + 1
	return 1 + PREFERENCE_SPREAD * (1 + cos (model.entIndex * areaId * timeMod))
end

local function BasePrice (model, step)
	if model.attributeRule and IsUncrossable (model, step.attributes) then return IMPASSABLE end
	if step.ladder and not model.ladders then return IMPASSABLE end
	if not step.traversable then return IMPASSABLE end
	local room = step.room
	if model.rooms and room ~= NO_ROOM and room ~= model.team and not model.winners then return IMPASSABLE end
	local distance, rise = step.distance, step.rise
	if not (rise < model.jumpHeight and rise >= -model.deathDropHeight) then return IMPASSABLE end
	if rise >= model.stepHeight then
		if model.jumpAdded then
			distance = distance + model.jumpAdded * distance
		else
			distance = distance * model.jumpScaled
		end
	end
	return distance * AreaWeight (model, step.areaId) + step.soFar
end

-- A checked model's price of the step; the lanes' penalty multiplies only the step's own cost.
local function PriceStep (model, step)
	local cost = BasePrice (model, step)
	local penalty, penalized = model.lanePenalty, model.penalized
	if penalty and cost ~= IMPASSABLE and penalized and penalized [step.areaId] then
		return step.soFar + (cost - step.soFar) * penalty
	end
	return cost
end

--- The total cost of a step on a walker model, by its Lua twin. A model with a `lanePenalty` scales
--- the cost of a step into an area of its `penalized` by it. A malformed model is refused with an
--- error naming the field.
---@param model table The walker model.
---@param step table `{ traversable, room, attributes, distance, rise, soFar, areaId, ladder }`: the
--- move into an area, `room` the team of the spawn room it lies in and `soFar` the cost before it.
---@return number cost The cost, the cost so far included, or `IMPASSABLE`.
function Price (model, step)
	CheckModel (model, 2)
	return PriceStep (model, step)
end

--- Makes a pricer of NextBot2's paths from a walker model, read once. On a server with the binary the
--- walker is held natively, by `nextsoldier.engine.CreatePathWalker`, and its search calls no Lua for
--- any link. A model missing a number it needs, or giving one of another kind, is refused with an
--- error naming the field, as the binary refuses it, and so is a binary loaded without
--- `CreatePathWalker`.
---@param model table The walker model, as a path strategy's `WalkerModel` gives it.
---@return userdata|nil handle The walker's handle, a path spec's `pricer`, or nil where the binary
--- is not loaded.
---@return table twin Its Lua twin, a path spec's `pricerTwin`: `{ Price (step), attributes }`.
function New (model)
	CheckModel (model, 2)
	local twin =
	{
		Price = function (step) return PriceStep (model, step) end,
		attributes = model.attributeRule and true or false
	}
	local engine = NextSoldier.engine
	if not engine then return nil, twin end
	if not engine.CreatePathWalker then
		error ("path_walker.New: " .. tostring (engine.CreatePathWalkerRefused or "the binary has no CreatePathWalker"), 2)
	end
	return engine.CreatePathWalker (model), twin
end

--- Makes the walker as a pricer of `graph.meshsearch`'s route searches, for which an area's mark is its
--- spawn room's team. A malformed model is refused as `New` refuses it.
---@param model table The walker model, as a path strategy's `WalkerModel` gives it.
---@return userdata|function pricer The handle of the walker the binary registered with foundation's
--- pricers (`nextsoldier.engine.CreateSearchWalker`), or, where the binary has none, a function
--- pricing each step by the twin.
function NewPricer (model)
	CheckModel (model, 2)
	local engine = NextSoldier.engine
	if engine and engine.CreateSearchWalker then return engine.CreateSearchWalker (model) end
	local walked = {}
	return function (step)
		walked.traversable, walked.room, walked.attributes = step.traversable, step.mark, step.attributes
		walked.distance, walked.rise, walked.soFar = step.distance, step.rise, step.soFar
		walked.areaId, walked.ladder = step.areaId, step.ladder
		return PriceStep (model, walked)
	end
end
