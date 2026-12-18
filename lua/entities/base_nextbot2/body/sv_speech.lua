-- Speech: what an NPC says by the response rules (lua/autorun/server/responserules.lua,
-- the ResponseRules service), and the line played: a sound (speak), one of a sentence
-- group's sentences (sentence: nextbot2.body.sentences, from the game's
-- scripts/sentences.txt), or text (print, a placeholder). Its state is self.state.speech:
-- its speaker, whose contexts its rules apply.
local Sentences = nextbot2.body.sentences

local Speech = {}

function Speech.New()
	return { speaker = ResponseRules:Speaker() }
end

-- the game's sentence groups, read once, when an NPC first says one
local groups

local function Groups()
	if not groups then
		groups = Sentences.Parse(file.Read("scripts/sentences.txt", "GAME") or "")
	end
	return groups
end

-- What each kind of line does, said by NPC at its sound level.
local PLAY = {
	speak = function(bot, value, level)
		bot:EmitSound(value, level, 100, 1, CHAN_VOICE)
	end,
	sentence = function(bot, value, level)
		EmitSentence(Sentences.Draw(Groups(), value, math.random), bot:GetPos(), bot:EntIndex(), CHAN_VOICE, 1, level)
	end,
	print = function(bot, value)
		print(("[%s #%d] %s"):format(bot:GetClass(), bot:EntIndex(), value))
	end,
}

--- Its criteria for the response rules: `healthfrac`, its health over its most, and `randomnum`, a
--- whole number from 0 to 100 drawn at each call. A class adds its own (its affiliation, its voice)
--- and calls it through.
---@return table criteria Each criterion's value by its name, a new table.
function ENT:GetSpeechCriteria()
	local most = self:GetMaxHealth()
	return {
		healthfrac = most > 0 and self:Health() / most or 0,
		randomnum = math.random(0, 100),
	}
end

--- Says a line the response rules choose for a concept, by its criteria with those given over them:
--- a sound, a sentence or a printed text.
---@param concept string The concept.
---@param criteria? table Criteria by name, added to its own (`GetSpeechCriteria`).
---@return table? said What it said, `{ rule, response, delay, soundLevel }`, or nil where no rule
--- answered.
function ENT:SpeakConcept(concept, criteria)
	local set = self:GetSpeechCriteria()
	for key, value in pairs(criteria or {}) do set[key] = value end
	local label = ("%s #%d"):format(self:GetClass(), self:EntIndex())
	local said = ResponseRules:Speak(self.state.speech.speaker, concept, set, CurTime(), label)
	if said then
		PLAY[said.response.kind](self, said.response.value, said.soundLevel)
		if self.DebugTraced then self:DebugStep("body", "says", ("%s: %s"):format(concept, tostring(said.response.value))) end
	end
	return said
end

return Speech
