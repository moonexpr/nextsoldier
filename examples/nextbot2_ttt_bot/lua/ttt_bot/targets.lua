-- Whom the TTT example bot fights: plain Lua with no GMod in it, so it runs under LuaJIT alone
-- (tests/lua/ttt_bot_targets_test.lua). The bot's class describes each player to it as a
-- candidate and is given back the one to fight, or none.
local Targets = {}

Targets.ROLE =
{
	INNOCENT = "innocent",
	DETECTIVE = "detective",
	TRAITOR = "traitor"
}
local ROLE = Targets.ROLE

-- How near another player must be, with a clear line, to witness what happens to someone.
Targets.WITNESS_RANGE = 800

-- Whether a player `distance` from someone, with or without a clear line to them, would see
-- what happens to them.
function Targets.IsWitness (distance, clearLine)
	return clearLine and distance <= Targets.WITNESS_RANGE
end

-------------------------------------------------------------------------------
-- What a bot remembers of the round: whom it saw kill, and who attacked it

local Memory = {}
Memory.__index = Memory

function Targets.NewMemory ()
	return setmetatable ({ suspects = {} }, Memory)
end

function Memory:Witnessed (who) self.suspects [who] = true end
function Memory:AttackedBy (who) self.suspects [who] = true end
function Memory:IsSuspect (who) return self.suspects [who] == true end
function Memory:Clear () self.suspects = {} end

-------------------------------------------------------------------------------
-- The choice

-- The nearest of the candidates that `wanted` admits, or nil.
local function Nearest (candidates, wanted)
	local nearest
	for _, candidate in ipairs (candidates) do
		if candidate.alive and not candidate.ally and wanted (candidate) then
			if not nearest or candidate.distance < nearest.distance then nearest = candidate end
		end
	end
	return nearest
end

local function IsSuspect (candidate) return candidate.suspect end
local function IsIsolated (candidate) return candidate.witnesses == 0 end

-- By role: what a bot with no suspect to fight does.
local OTHERWISE =
{
	-- an innocent, and a detective, leave alone whoever has done nothing
	[ROLE.INNOCENT] = function () return nil end,
	[ROLE.DETECTIVE] = function () return nil end,
	-- a traitor takes the nearest player nobody else would see die
	[ROLE.TRAITOR] = function (candidates) return Nearest (candidates, IsIsolated) end
}

-- Whom a bot of this role fights: the nearest living suspect (one it saw kill, or who attacked
-- it), else what its role says. A candidate is { who, alive, distance, suspect, ally (a fellow
-- traitor, to a traitor), witnesses (how many others would see it attacked) }.
function Targets.Choose (role, candidates)
	local otherwise = OTHERWISE [role]
	if not otherwise then error ("no TTT role " .. tostring (role), 2) end
	return Nearest (candidates, IsSuspect) or otherwise (candidates)
end

return Targets
