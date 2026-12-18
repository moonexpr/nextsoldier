-- Motion's port (sv_motion's ENGINE) over an NPC: what its locomotion's tick asks
-- of the engine, each a call on the NPC, its engine locomotion (bot.loco), its
-- path, or the NPC itself (what it sees is its vision's, asked through the NPC). sv_locomotion makes one a life and checks it against the
-- port.
--   New(bot, loco) -> an engine; loco is its locomotion state (sv_locomotion),
--   whose Traits says whether a path has a ladder on it
local IsValid, Vector, vector_origin, setmetatable = IsValid, Vector, vector_origin, setmetatable

local _M = {}
setfenv (1, _M)

local Engine = {}
Engine.__index = Engine

function New (bot, loco)
	return setmetatable ({ bot = bot, loco = loco }, Engine)
end

function Engine:Stop () self.bot.loco:SetVelocity (vector_origin) end

-- A climb's point may be a Vector or a plain { x, y, z } (a math.curve's).
function Engine:Place (p) self.bot:SetPos (Vector (p.x, p.y, p.z)) end

function Engine:Approach (target) self.bot.loco:Approach (target:GetPos (), 1) end
function Engine:Follow (path) path:Update (self.bot) end

-- A ladder on its path climbed now: only a path whose segments have one, and
-- only if the NPC is where it mounts it (its locomotion's ClimbPathLadder begins the climb).
function Engine:ClimbsLadder (path)
	return self.loco:Traits (path).ladder and self.loco:ClimbPathLadder (path)
end

function Engine:Valid (thing) return IsValid (thing) end

function Engine:VisibleEnemy ()
	local bot = self.bot
	local enemy = bot:GetEnemy ()
	if enemy and bot:CanSeeEntity (enemy) then return enemy:GetPos () end
	return nil
end

function Engine:Face (pos) self.bot.loco:FaceTowards (pos) end

return _M
