-- An actor's attention requests as coroutines (base_nextbot2's sv_vision): each a
-- run, kept by its key, that does its part (asks its vision to look somewhere)
-- and yields how many seconds until it wants to again; returning ends it. Only
-- the runs that are due are resumed, so a request that follows someone for
-- three seconds costs a resume a look round, not a fresh ask from its class.
--
-- A run's error comes out of Start or Resume with its own traceback: it is
-- ours, and a quiet one would leave a head that never looks again.
local create, resume, status = coroutine.create, coroutine.resume, coroutine.status
local error, pairs, setmetatable, tostring = error, pairs, setmetatable, tostring
local traceback = debug.traceback
module ("nextbot2.body.watching")

--- An actor's attention requests as runs, each a coroutine kept by a key.
---@class nextbot2.body.watching.Runs
local Runs = {}
Runs.__index = Runs

--- Makes a set with no runs.
---@return nextbot2.body.watching.Runs runs
function New ()
	-- key -> { co, at }; soonest: no run is due before it, so most ticks cost one compare
	return setmetatable ({ runs = {}, soonest = 1 / 0 }, Runs)
end

-- The run resumed with now: kept with its next time, or let go once done.
local function Step (self, key, run, now)
	local ok, wait = resume (run.co, now)
	if not ok then
		self.runs [key] = nil
		error (("watching %s: %s\n%s"):format (tostring (key), tostring (wait), traceback (run.co)), 0)
	end
	if status (run.co) == "dead" then
		if self.runs [key] == run then self.runs [key] = nil end
		return
	end
	run.at = now + (wait or 0)
	if run.at < self.soonest then self.soonest = run.at end
end

--- Starts a run at once, in place of any run the key had. Inside it, `coroutine.yield (seconds)` waits
--- that long and gives the time it is resumed at; returning ends the run. An error in the run is
--- raised here or from `Resume`, with the run's own traceback.
---@param key any What the run is kept by.
---@param fn fun(now: number) The run.
---@param now number The time, in seconds.
---@return nil
function Runs:Start (key, fn, now)
	local run = { co = create (fn), at = now }
	self.runs [key] = run
	Step (self, key, run, now)
end

--- Resumes every run whose wait is up, with the time.
---@param now number The time, in seconds.
---@return nil
function Runs:Resume (now)
	if now < self.soonest then return end
	-- the due ones first, so a run starting another does not upset the walk
	local due = {}
	for key, run in pairs (self.runs) do
		if run.at <= now then due [key] = run end
	end
	self.soonest = 1 / 0
	for _, run in pairs (self.runs) do
		if run.at > now and run.at < self.soonest then self.soonest = run.at end
	end
	for key, run in pairs (due) do
		if self.runs [key] == run then Step (self, key, run, now) end
	end
end

--- Makes every run due at the next `Resume`, for something pressing.
---@return nil
function Runs:Wake ()
	for _, run in pairs (self.runs) do run.at = -1 / 0 end
	self.soonest = -1 / 0
end

--- Ends a key's run.
---@param key any What the run is kept by.
---@return nil
function Runs:Stop (key)
	self.runs [key] = nil
end

--- Whether a key has a run.
---@param key any What the run is kept by.
---@return boolean running True where it has one.
function Runs:Running (key)
	return self.runs [key] ~= nil
end
