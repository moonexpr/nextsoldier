-- What the debug layer (sv.lua, nb2_debug) shows of an actor, whatever runs it: its subject, the
-- port SUBJECT. An actor of its own answers from its entity (base_nextbot2 and the classes on it), or
-- from its input controller, the player handed it (a NextBotPlayer, nextbot2.player); a host
-- offers the actors it runs that the engine knows only as players (a bot player on the engine's
-- trees, whose vision the host holds) through the hook
-- NextBot2DebugBots(found), each as found[ent] = a subject.
local Port = core.port
local ipairs, pairs, setmetatable = ipairs, pairs, setmetatable
module ("nextbot2.debug.subjects")

--- The port a subject answers, a `core.port`: what the debug layer shows of an actor, whatever runs it.
---@class nextbot2.debug.subjects.SUBJECT
---@type nextbot2.debug.subjects.SUBJECT
---@field Stack fun(self): className: string, frames: table The actor's class name and its behaviour's
--- stack, as `DebugStack` gives it.
---@field Watch fun(self, log: table?): nil Has `log`, a `nextbot2.debug.model.BehaviorLog`, hear each
--- change of the actor's behaviour; nil hears none.
---@field PathWatch fun(self, watch: table?): nil Has the actor's path searches reported as
--- `OnPathComputed` while `watch`, as `nextbot2.debug.model.PathWatch` gives it, is set; nil reports
--- none.
---@field Vision fun(self): vision: userdata|nil The actor's vision itself, its `CLuaNextBotVision`, or
--- nil.
---@field GetVisionParameters fun(self): parameters: table|nil The keys the actor's vision is made with,
--- its class's `Vision` or, for an actor a host offers, what the host names: its reaction, range,
--- `fieldOfView`, `noticeNear` and the rest; or nil.
---@field Look fun(self): look: table|nil Where the actor's head turns, `{ looking, lookAt, look, urgent }`
--- as `base_nextbot2` networks it, or nil.
SUBJECT = Port.New (
	"nextbot2.debug subject",
	{ "Stack", "Watch", "PathWatch", "Vision", "GetVisionParameters", "Look" }
)

-- An actor of its own, answering from its entity.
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

--- The subject of an actor of its own, made once for each actor and input controller: from its input
--- controller where it has one, else from its entity.
---@param ent Entity The actor: a `base_nextbot2` entity, or a bot player.
---@param inputController table? The bot player's input controller, `nextbot2.player.InputController
--- (ply)`.
---@return nextbot2.debug.subjects.SUBJECT subject
function Of (ent, inputController)
	local subject = made [ent]
	if not subject or subject.inputController ~= inputController then
		subject = inputController and setmetatable ({ ent = ent, inputController = inputController }, Controlled)
			or setmetatable ({ ent = ent }, Own)
		made [ent] = subject
	end
	return subject
end

--- Every actor's subject: each of the layer's own actors as `Of` makes it, then each a host offered
--- through the hook `NextBot2DebugBots`, held to `SUBJECT`. A host's subject wins for an actor both
--- name.
---@param own table The layer's own actors, a list of entities.
---@param offered table What hosts offered, entity -> subject.
---@param inputControllerOf function? `inputControllerOf (ent)`: an actor's input controller or nil, as
--- `nextbot2.player.InputController`.
---@return table subjects A new table, entity -> subject.
function Collect (own, offered, inputControllerOf)
	local all = {}
	for _, ent in ipairs (own) do all [ent] = Of (ent, inputControllerOf and inputControllerOf (ent)) end
	for ent, subject in pairs (offered) do all [ent] = SUBJECT:Check (subject) end
	return all
end
