-- What base_nextbot2's locomotion does each tick (sv_locomotion holds it), as a
-- state machine (foundation's generator.state_machine) that reaches the engine
-- only through its port, so it runs under LuaJIT against a fake:
--   idle         nothing asked of it lately: it stands
--   climbing     a climb under way (PerformClimb): moved along its curve, its
--                momentum stopped, until its duration is out; nothing else
--                moves it
--   approaching  a target approached straight on, off its path (Chase)
--   following    the path its intention follows, once a tick, unless a ladder
--                on it is climbed instead
-- Whatever its state, an enemy in sight is faced (its path walked sideways or
-- backing, as a player fights).
--
--   New(changing) -> a model: changing(from, to) is told each change of state
--   Tick(model, engine, now)   one tick; engine is checked against ENGINE
--   ENGINE                     the port: what it asks of the engine
local Port, StateMachine, Curve = core.port, generator.state_machine, math.curve
local min, setmetatable = math.min, setmetatable

local _M = {}
setfenv (1, _M)

-- A path is followed, or a target approached, every tick while its intention asked
-- for it this recently: its intention runs at the engine's NextBot rate, slower with
-- many NPCs, its locomotion every tick, as TF2's does.
FOLLOW_HOLD = 0.5

IDLE, CLIMBING, APPROACHING, FOLLOWING = "idle", "climbing", "approaching", "following"

ENGINE = Port.New ("base_nextbot2 locomotion", {
	"Stop",          -- its momentum stopped
	"Place",         -- set at a point
	"Approach",      -- toward a target, straight on
	"Follow",        -- along a path, one step
	"ClimbsLadder",  -- whether a ladder on its path is climbed now, begun if so
	"Valid",         -- whether a target or path still is
	"VisibleEnemy",  -- the position of an enemy it sees, or nil
	"Face"           -- turned toward a position
})

local Model = {}
Model.__index = Model

-- The definition for a changing hook: one per hook, the machine telling it each change.
local function Definition (changing)
	return StateMachine.Define ({
		name = "base_nextbot2 locomotion",
		states = { IDLE, CLIMBING, APPROACHING, FOLLOWING },
		changing = function (from, to) if changing then changing (from, to) end end
	})
end

function New (changing)
	return setmetatable ({
		machine = Definition (changing):New (IDLE),
		-- the climb under way: { curve (a math.curve) or at(t), began, duration, done }
		climb = nil,
		-- a target approached straight on, or nil
		approach = nil,
		-- the path its intention follows, or nil
		path = nil,
		-- when its intention last asked it to move, and when its path was last followed
		followedAt = 0,
		followed = 0
	}, Model)
end

-- A climb's curve, from a spec that gives one or only at(t).
function ClimbCurve (spec)
	return spec.curve or Curve.New (spec.at)
end

local function Into (model, state)
	if model.machine:State () ~= state then model.machine:Transition (state) end
end

-- One step of the climb under way: placed at its point now, finished at its end.
local function Climb (model, engine, now)
	local climb = model.climb
	local t = min (1, (now - climb.began) / climb.duration)
	engine:Stop ()
	engine:Place (ClimbCurve (climb):At (t))
	if t >= 1 then
		model.climb = nil
		if climb.done then climb.done () end
	end
end

function Tick (model, engine, now)
	if model.climb then
		Into (model, CLIMBING)
		Climb (model, engine, now)
		return
	end
	local asked = now - model.followedAt <= FOLLOW_HOLD
	local path = model.path
	if asked and model.approach and engine:Valid (model.approach) then
		Into (model, APPROACHING)
		engine:Approach (model.approach)
	elseif asked and path and engine:Valid (path) then
		Into (model, FOLLOWING)
		-- not twice a tick: Move, its intention's, may have followed it already
		if model.followed ~= now and not engine:ClimbsLadder (path) then engine:Follow (path) end
	else
		Into (model, IDLE)
	end
	local enemy = engine:VisibleEnemy ()
	if enemy then engine:Face (enemy) end
end

return _M
