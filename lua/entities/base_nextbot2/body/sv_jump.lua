-- The activity a body's jump plays, by what it holds and what its model has. The
-- families of model name theirs differently and have only their own: a TF2 model
-- ACT_MP_JUMP_<PHASE>_<SLOT>, by weapon slot and phase; a GMod player model
-- ACT_HL2MP_JUMP_<HOLD>, by hold type, one for going up and coming down, and no
-- plain one (empty hands jump as a SLAM's holder, as GMod's players do); an HL2
-- NPC's ACT_JUMP and ACT_GLIDE. So no model is named here: what a model has decides.
--
-- Candidates(hold, phase) -> the activities' names, best first.
-- Pick(hold, phase, has) -> the first has(name) answers true of, or nil: this
--   model has no jump.
local ipairs = ipairs
local Acts = nextbot2.body.acts
local _M = {}
setfenv (1, _M)

START, FLOAT, LAND = "START", "FLOAT", "LAND"

-- A phase's move in TF2's acts (nextbot2.body.acts names both families' player acts: a hold
-- type's TF2 slot, what is not a secondary's or a melee's jumping as with a primary, and its
-- name in a GMod player model's acts).
local TF2_MOVES = { [START] = "JUMP_START", [FLOAT] = "JUMP_FLOAT", [LAND] = "JUMP_LAND" }
local HL2MP_MOVE = "JUMP"

local NPC_ACTS = { [START] = "ACT_JUMP", [FLOAT] = "ACT_GLIDE", [LAND] = "ACT_LAND" }

function Candidates (hold, phase)
	local names = Acts.Names (Acts.TF2, TF2_MOVES [phase], Acts.SlotOf (hold))
	if phase ~= LAND then
		-- the hold's by name even with empty hands, then a SLAM holder's
		names [#names + 1] = Acts.Name (Acts.HL2MP, HL2MP_MOVE, hold)
		names [#names + 1] = Acts.PlainName (Acts.HL2MP, HL2MP_MOVE)
	end
	names [#names + 1] = NPC_ACTS [phase]
	return names
end

function Pick (hold, phase, has)
	for _, name in ipairs (Candidates (hold, phase)) do
		if has (name) then return name end
	end
	return nil
end

return _M
