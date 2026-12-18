-- What a component turned off is built as (base_nextbot2's ENT.NextBotFeatures): each answers its component's
-- whole interface (nextbot2.components.INTERFACES) and does nothing, so the bot asks it as it
-- asks any other and never checks whether it is there.
local components = nextbot2.components
local error, setmetatable, D_NU = error, setmetatable, D_NU

module ("nextbot2.components.standins")

-- Events, for a vision with none: shared, so written to by no one.
local NO_EVENTS = setmetatable ({},
	{
		__newindex = function () error ("a blind vision's events are none, and stay none", 2) end
	}
)

--- The vision stand-in. It sees and hears no one, so its bot has no enemy and its class is told of
--- none, and hurt or heard, it notes nothing. It is never stressed, so every climb its bot makes is
--- rewarded as one made unseen. It has no head to turn, so its focus never changes. It holds no
--- relations, joins no faction and regards everyone as neutral, and it takes no notice of urgency
--- or of a threat it is pinned to.
---@type table
BLIND = {}
function BLIND:Look () end
function BLIND:Events () return NO_EVENTS end
function BLIND:Enemy () return nil end
function BLIND:Visible (ent) return false end
function BLIND:Recognized (ent, now) return false end
function BLIND:Estimate (ent, at) return nil end
function BLIND:Stress (now) return 0 end
function BLIND:Hurt (ent) end
function BLIND:Hear (ent, pos) end
function BLIND:Reset () end
function BLIND:Attend (key, pos, priority, seconds) end
function BLIND:Unattend (key) end
function BLIND:SetRelation (ent, disposition, priority) end
function BLIND:SetFactionRelation (faction, disposition, priority) end
function BLIND:Join (faction) end
function BLIND:Leave (faction) end
function BLIND:Factions () return {} end
function BLIND:Disposition (ent) return D_NU, 0 end
function BLIND:SetUrgency (urgency) end
function BLIND:Pin (ent) end

--- The body stand-in. It plays nothing, since the engine's own body calls `BodyUpdate`, where a class
--- animates its model. It never crouches, and asked to, it raises an error: it has no posture.
---@type table
HEADLESS = {}
function HEADLESS:Tick () end
function HEADLESS:Reset () end
function HEADLESS:IsCrouching () return false end
function HEADLESS:SetCrouching (crouching)
	error ("its body is off (ENT.NextBotFeatures.body): it has no posture to crouch", 2)
end

--- The locomotion stand-in. It follows no path and makes no climb; asked to (`Chase`, `Follow`,
--- `Precise`, `PlanFollow`, `Begin`), it raises an error, its class's mistake. Its bot's own GMod
--- locomotion (`bot.loco`) is still paced, so a class that moves the bot itself moves it at its pace.
---@type table
Still = {}
Still.__index = Still

-- Level 3: the bot's method that asked, past the stand-in's own.
local function Refused (what)
	error ("its locomotion is off (ENT.NextBotFeatures.locomotion): it cannot " .. what, 3)
end

function Still.New (bot) return setmetatable ({ bot = bot }, Still) end
function Still:Update (now) end
function Still:Climb () return nil end
function Still:CanClimb () return false end
function Still:Begin (climb) Refused ("climb") end
function Still:EndClimb () end
function Still:Chase (target, now) Refused ("chase") end
function Still:Follow (goal, tolerance, now) Refused ("follow a path") end
function Still:Precise (goal, now) Refused ("follow a path") end
function Still:PlanFollow (goal, tolerance, now) Refused ("plan a path") end
function Still:Path () return nil end
function Still:Repath () end
function Still:Arrived (goal, within) return false end
function Still:Pace (speed, now) self.bot.loco:SetDesiredSpeed (speed) end
function Still:Land (now) end
function Still:Hold (seconds, now) end

--- The stand-ins' implementations by component, as `nextbot2.components.Parts` takes them.
---@type table<string, table>
SPECS =
{
	[components.LOCOMOTION] = { make = function (bot) return Still.New (bot) end },
	[components.BODY] = { make = function () return HEADLESS end },
	[components.VISION] = { make = function () return BLIND end }
}
