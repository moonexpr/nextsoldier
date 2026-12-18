-- Whether a body's hull fits each area of the nav mesh and crosses each link, as its paths are
-- priced by (a path spec's clearance): what is measured, under what, and what a tick may spend on
-- it. The measuring, by the engine's own traces, and every verdict are the binary's
-- (nextbot2.engine's HullClearance, ReadNavAreas, MeasureClearances, ForgetClearances), which a
-- search (engine.ComputePath) reads with no Lua run. A search measures nothing: an area or a link
-- not measured yet is taken to fit, and measured first in the ticks after; IsWarm () on the handle
-- says whether all are.
-- Whoever hears of a change on the mesh calls RereadMesh or ForgetVerdicts: the mode hosting
-- NextBot2. The mesh is read again without being told when its areas are more or fewer, and when a
-- search meets a link it lacks.
local CurTime, hook, navmesh, tostring = CurTime, hook, navmesh, tostring
local CreateConVar, FCVAR_ARCHIVE = CreateConVar, FCVAR_ARCHIVE
local engine = nextbot2.engine
module ("nextbot2.locomotion.clearance")

local DEFAULT_BUDGET_MS, MS = 2, 1000
-- How long after a reading a search's unknown link has the mesh read again, at the least.
local REREAD_SECONDS = 1

local BUDGET = CreateConVar ("nextbot2_clearance_ms", tostring (DEFAULT_BUDGET_MS), FCVAR_ARCHIVE,
	"What measuring NextBot2 bots' hulls against the nav mesh may take of one tick, in ms", 0, 1000)

-- Whether a body has asked; how many areas the mesh had as it was read (nil: to be read), and when.
local isAsked, readCount, readAt = false, nil, 0

-- A player's standing hull, whatever its posture as it asks (its collision bounds are its ducked
-- hull while it ducks); any other entity's collision bounds.
local function HullOf (entity)
	if entity.GetHull then return entity:GetHull () end
	return entity:GetCollisionBounds ()
end

--- The clearance of an entity's hull under a trace mask, which a path spec takes as its `clearance`.
--- A player's hull is its standing one, whatever its posture as it asks, and any other entity's is
--- its collision bounds. Where the entity has a `CrouchHeight`, it is measured crouched where the
--- mesh says to crouch. Every body of the same measures shares one clearance.
---@param entity Entity The body.
---@param mask number The trace mask the hull is measured under (`MASK_*`).
---@param climb? number How high the body climbs over what stands across a link, in units.
---@return userdata|nil clearance The clearance handle, or nil where the binary measures none, for the
--- reason in `nextbot2.engine.HullClearanceRefused`; its paths are then priced as the mesh has it.
function OfBody (entity, mask, climb)
	if not (engine and engine.HullClearance) then return nil end
	isAsked = true
	local mins, maxs = HullOf (entity)
	return engine.HullClearance (mins, maxs, mask, entity.CrouchHeight, climb)
end

--- Has the mesh read again at the next tick, for a mode that heard its links change. Each verdict on
--- what is as it was is kept. The mesh is read again without this when its areas are more or fewer,
--- and within a second of a search meeting a link it lacks.
---@return nil
function RereadMesh ()
	readCount = nil
end

--- Drops every verdict at once, to be measured again, for a mode that heard what stands on the mesh
--- change: a brush switched on or off, moved, made or removed. It does nothing where the binary
--- measures no clearance.
---@return nil
function ForgetVerdicts ()
	if not (engine and engine.HullClearance) then return end
	engine.ForgetClearances ()
	readCount = nil
end

local function ReadMesh (count)
	readCount, readAt = count, CurTime ()
	engine.ReadNavAreas (navmesh.GetAllNavAreas ())
end

-- Polled: GMod has no event for an area made or removed.
local function MeasureBudget ()
	if not isAsked then return end
	local count = navmesh.GetNavAreaCount ()
	if count == 0 then return end
	if count ~= readCount then ReadMesh (count) end
	local _, isOutdated = engine.MeasureClearances (BUDGET:GetFloat () / MS)
	if isOutdated and CurTime () - readAt >= REREAD_SECONDS then ReadMesh (count) end
end

if engine and engine.HullClearance then hook.Add ("Tick", "nextbot2/clearance", MeasureBudget) end
