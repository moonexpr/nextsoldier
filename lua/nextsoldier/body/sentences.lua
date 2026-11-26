-- The game's sentences (scripts/sentences.txt), in groups: a sentence is a
-- line "NAME words...", and its group is its name without the trailing
-- number (COMBINE_PAIN0, COMBINE_PAIN1 are COMBINE_PAIN), as Source's
-- SENTENCEG_Init forms them; a name with no number is a group of one. What
-- the response rules' sentence line names (responserules' KINDS) is a
-- group, one of whose sentences is said at random, as SENTENCEG_PlayRndSz
-- says one; GMod's EmitSentence plays it.
--
--   Parse(text) -> groups: NAME -> its sentences' names, in file order
--   Draw(groups, name, random) -> a sentence's name; name in any case, as
--     Source looks groups up; random is math.random's shape. An unknown
--     group is refused with UNKNOWN_GROUP.
--
-- Pure: base_nextbot2 reads the file and plays what it draws (sv_speech).
local error, tostring = error, tostring
local upper = string.upper
module ("nextsoldier.body.sentences")

UNKNOWN_GROUP = "UnknownSentenceGroup"

function Parse (text)
	local groups = {}
	for line in text:gmatch ("[^\r\n]+") do
		local name = line:match ("^%s*([%w_]+)%s")
		if name then
			local group = upper (name:gsub ("%d+$", ""))
			if group == "" then group = upper (name) end
			local members = groups [group] or {}
			groups [group] = members
			members [#members + 1] = name
		end
	end
	return groups
end

function Draw (groups, name, random)
	local members = groups [upper (name)]
	if not members then
		error (("%s: %s"):format (UNKNOWN_GROUP, tostring (name)), 2)
	end
	return members [random (#members)]
end
