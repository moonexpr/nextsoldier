-- The game's sentences (scripts/sentences.txt), in groups: a sentence is a
-- line "NAME words...", and its group is its name without the trailing
-- number (COMBINE_PAIN0, COMBINE_PAIN1 are COMBINE_PAIN), as Source's
-- SENTENCEG_Init forms them; a name with no trailing number is its own
-- group's name (HG_ALERT goes with HG_ALERT1). What the response rules'
-- sentence line names (responserules' KINDS) is a group, one of whose
-- sentences is said at random, as SENTENCEG_PlayRndSz says one; GMod's
-- EmitSentence plays it.
--
-- Pure: base_nextbot2 reads the file and plays what it draws (sv_speech).
local error, tostring = error, tostring
local upper = string.upper
module ("nextbot2.body.sentences")

--- The refusal `Draw` raises for a group that does not exist, at the start of its message.
UNKNOWN_GROUP = "UnknownSentenceGroup"

--- Reads the sentences file's text into groups. A sentence's group is its name without its trailing
--- number, and a name with no trailing number is its own group's name, so `HG_ALERT` and `HG_ALERT1`
--- are both in the group `HG_ALERT`. A name made only of digits is a group by its whole name.
---@param text string The text of `scripts/sentences.txt`.
---@return table groups Each group's name, upper case, to the list of its sentences' names in file order.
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

--- Picks one sentence of a group at random. A group that does not exist is refused with
--- `UNKNOWN_GROUP`, blamed on the caller.
---@param groups table The groups, as `Parse` reads them.
---@param name string The group's name, in any case, as Source looks groups up.
---@param random fun(n: number): number A draw from 1 to n, as `math.random` makes one.
---@return string sentence The sentence's name.
function Draw (groups, name, random)
	local members = groups [upper (name)]
	if not members then
		error (("%s: %s"):format (UNKNOWN_GROUP, tostring (name)), 2)
	end
	return members [random (#members)]
end
