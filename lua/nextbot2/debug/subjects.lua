-- What the debug layer (sv.lua, nb2_debug) shows of a bot, whatever runs it: its subject, the
-- port SUBJECT. A bot of its own answers from its entity (base_nextbot2 and the classes on it), or
-- from its brain, the player handed it (a NextBotPlayer, nextbot2.player); a host offers the bots it runs that the engine knows only as players (a bot
-- player on the engine's trees, whose vision the host holds) through the hook
-- NextBot2DebugBots(found), each as found[ent] = a subject.
--
--   SUBJECT: Stack() -> class name, frames (its behaviour, as DebugStack gives it); Watch(log)
--     (log hears each change of it, nil: none); PathWatch(watch) (its path searches reported
--     as OnPathComputed while watched, nil: not); Vision() -> its CLuaNextBotVision or nil;
--     Sight() -> its sight's overrides (fieldOfView, noticeNear) or nil; Look() -> where its
--     head turns ({ looking, lookAt, look, urgent }, base_nextbot2's networked look) or nil
--   Of(ent[, brain]) -> the subject of a bot of its own, made once: from its brain when it has
--     one, else from its entity
--   Collect(own, offered[, brainOf]) -> ent -> subject: each of own (entities) as its own, its
--     brain brainOf(ent) (nextbot2.player.Brain), then each offered (ent -> subject) held to
--     SUBJECT, a host's subject for an entity both name
local Port = core.port
local ipairs, pairs, setmetatable = ipairs, pairs, setmetatable
module ("nextbot2.debug.subjects")

SUBJECT = Port.New ("nextbot2.debug subject", { "Stack", "Watch", "PathWatch", "Vision", "Sight", "Look" })

-- A bot of its own, answering from its entity.
local Own = {}
Own.__index = Own

function Own:Stack () return self.ent:DebugStack () end
function Own:Watch (log) self.ent:DebugWatch (log) end
function Own:PathWatch (watch) self.ent.DebugPathWatch = watch end
function Own:Vision () return self.ent.vision end
function Own:Sight () return self.ent.Sight end

function Own:Look ()
	local state = self.ent.state
	return state and state.net
end

-- A bot player, answering from its brain, handed the player.
local Brained = {}
Brained.__index = Brained

function Brained:Stack () return self.brain:DebugStack (self.ent) end
function Brained:Watch (log) self.brain:DebugWatch (self.ent, log) end
function Brained:PathWatch (watch) self.brain.DebugPathWatch = watch end
function Brained:Vision () return nil end
function Brained:Sight () return self.brain.Sight end
function Brained:Look () return self.brain.state.net end

local made = setmetatable ({}, { __mode = "k" })

function Of (ent, brain)
	local subject = made [ent]
	if not subject or subject.brain ~= brain then
		subject = brain and setmetatable ({ ent = ent, brain = brain }, Brained) or setmetatable ({ ent = ent }, Own)
		made [ent] = subject
	end
	return subject
end

function Collect (own, offered, brainOf)
	local all = {}
	for _, ent in ipairs (own) do all [ent] = Of (ent, brainOf and brainOf (ent)) end
	for ent, subject in pairs (offered) do all [ent] = SUBJECT:Check (subject) end
	return all
end
