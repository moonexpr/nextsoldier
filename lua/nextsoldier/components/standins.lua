-- What a cut component is built as (base_nextbot2's ENT.Cut): each answers its component's
-- whole interface (nextsoldier.components.INTERFACES) and does nothing, so the bot asks it as it
-- asks any other and never checks whether it is there.
--   BLIND     vision: sees and hears no one, so it has no enemy and tells its class nothing;
--             hurt or heard, it notes nothing; it is never violent about anything, so every
--             scramble its bot makes is rewarded as one made unseen
--   HEADLESS  body: plays nothing (the engine's own IBody calls BodyUpdate, where a class
--             animates its model), never crouches (crouching it is refused: no posture), and its
--             head is not there, so it looks at nothing and has no focus
--   Still     locomotion: follows no path and makes no scramble; asked to (Chase, Follow,
--             Precise, PlanFollow, Begin), it refuses with an error, which is its class's
--             mistake. Its bot's engine locomotion (bot.loco, GMod's) is paced as ever, so a
--             class that moves it itself moves it at its pace
-- SPECS are their implementations, by component, as nextsoldier.components.Parts takes them.
local components = nextsoldier.components
local error, setmetatable = error, setmetatable

module("nextsoldier.components.standins")

-- Events, for a vision with none: shared, so written to by no one.
local NO_EVENTS = setmetatable({}, {
	__newindex = function() error("a blind vision's events are none, and stay none", 2) end,
})

BLIND = {}
function BLIND:Look() end
function BLIND:Events() return NO_EVENTS end
function BLIND:Enemy() return nil end
function BLIND:Visible(ent) return false end
function BLIND:Recognized(ent, now) return false end
function BLIND:Estimate(ent, at) return nil end
function BLIND:Violence(now) return 0 end
function BLIND:Hurt(ent) end
function BLIND:Hear(ent, pos) end
function BLIND:Reset() end

HEADLESS = {}
function HEADLESS:Tick() end
function HEADLESS:Reset() end
function HEADLESS:IsCrouching() return false end
function HEADLESS:SetCrouching(crouching)
	error("its body is cut (ENT.Cut.body): it has no posture to crouch", 2)
end
function HEADLESS:Attend(key, pos, priority, seconds) end
function HEADLESS:Focus() return nil end
function HEADLESS:Forget(key) end

Still = {}
Still.__index = Still

-- Level 3: the bot's method that asked, past the stand-in's own.
local function Refused(what)
	error("its locomotion is cut (ENT.Cut.locomotion): it cannot " .. what, 3)
end

function Still.New(bot) return setmetatable({ bot = bot }, Still) end
function Still:Update(now) end
function Still:ScrambleUpdate(now) return false end
function Still:Scrambling() return nil end
function Still:CanScramble() return false end
function Still:Begin(scramble) Refused("scramble") end
function Still:Halt() end
function Still:Chase(target, now) Refused("chase") end
function Still:Follow(goal, tolerance, now) Refused("follow a path") end
function Still:Precise(goal, now) Refused("follow a path") end
function Still:PlanFollow(goal, tolerance, now) Refused("plan a path") end
function Still:Path() return nil end
function Still:Repath() end
function Still:Pace(speed, now) self.bot.loco:SetDesiredSpeed(speed) end
function Still:Land(now) end
function Still:Hold(seconds, now) end

SPECS = {
	[components.LOCOMOTION] = { make = function(bot) return Still.New(bot) end },
	[components.BODY] = { make = function() return HEADLESS end },
	[components.VISION] = { make = function() return BLIND end },
}
