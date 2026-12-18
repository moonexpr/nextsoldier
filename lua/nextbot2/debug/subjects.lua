-- What the debug layer (sv.lua, nb2_debug) shows of a bot, whatever runs it: its subject, the
-- port SUBJECT. A bot of its own answers from its entity (base_nextbot2 and the classes on it), or
-- from its input controller, the player handed it (a NextBotPlayer, nextbot2.player); a host
-- offers the bots it runs that the engine knows only as players (a bot player on the engine's
-- trees, whose vision the host holds) through the hook
-- NextBot2DebugBots(found), each as found[ent] = a subject.
--
--   SUBJECT: Stack() -> class name, frames (its behaviour, as DebugStack gives it); Watch(log)
--     (log hears each change of it, nil: none); PathWatch(watch) (its path searches reported
--     as OnPathComputed while watched, nil: not); Vision() -> its CLuaNextBotVision or nil;
--     GetVisionParameters() -> the keys its class's vision is made with (its Vision: reaction,
--     range, fieldOfView, noticeNear...) or nil; Look() -> where its head turns ({ looking,
--     lookAt, look, urgent }, base_nextbot2's networked look) or nil
--   Of(ent[, inputController]) -> the subject of a bot of its own, made once: from its input
--     controller when it has one, else from its entity
--   Collect(own, offered[, inputControllerOf]) -> ent -> subject: each of own (entities) as its
--     own, its input controller inputControllerOf(ent) (nextbot2.player.InputController), then
--     each offered (ent -> subject) held to SUBJECT, a host's subject for an entity both name
local Port = core.port
local ipairs, pairs, setmetatable = ipairs, pairs, setmetatable
module ("nextbot2.debug.subjects")

SUBJECT = Port.New (
	"nextbot2.debug subject",
	{ "Stack", "Watch", "PathWatch", "Vision", "GetVisionParameters", "Look" }
)

-- A bot of its own, answering from its entity.
local Own = {}
Own.__index = Own

function Own:Stack () return self.ent:DebugStack () end
function Own:Watch (log) self.ent:DebugWatch (log) end
function Own:PathWatch (watch) self.ent.DebugPathWatch = watch end
function Own:Vision () return self.ent.vision end
function Own:GetVisionParameters () return self.ent.Vision end

function Own:Look ()
	local state = self.ent.state
	return state and state.net
end

-- A bot player, answering from its input controller, handed the player.
local Controlled = {}
Controlled.__index = Controlled

function Controlled:Stack () return self.inputController:DebugStack (self.ent) end
function Controlled:Watch (log) self.inputController:DebugWatch (self.ent, log) end
function Controlled:PathWatch (watch) self.inputController.DebugPathWatch = watch end
function Controlled:Vision () return nil end
function Controlled:GetVisionParameters () return self.inputController.Vision end
function Controlled:Look () return self.inputController.state.net end

local made = setmetatable ({}, { __mode = "k" })

function Of (ent, inputController)
	local subject = made [ent]
	if not subject or subject.inputController ~= inputController then
		subject = inputController and setmetatable ({ ent = ent, inputController = inputController }, Controlled)
			or setmetatable ({ ent = ent }, Own)
		made [ent] = subject
	end
	return subject
end

function Collect (own, offered, inputControllerOf)
	local all = {}
	for _, ent in ipairs (own) do all [ent] = Of (ent, inputControllerOf and inputControllerOf (ent)) end
	for ent, subject in pairs (offered) do all [ent] = SUBJECT:Check (subject) end
	return all
end
