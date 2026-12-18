-- The live bots walked as GMod walks its players and entities (player.Iterator, ents.Iterator):
-- for i, value in nextbot2.NPCIterator () do, ipairs over an array kept until its set changes, so
-- a loop builds no table. The NPCs are nextbot2.bots, a weak set kept by its own Add and Remove
-- (read through its metatable, so they are no keys among the bots); the bot players are those
-- nextbot2.player drives (nextbot2.player.Driven). A weak set loses an entry with no notice, so
-- what is kept is dropped by Add and Remove and by the hooks OnEntityCreated and EntityRemoved,
-- which also takes a removed entity out of the set: a kept array never hands out a removed one.
-- The server's alone: clients make no bot, and nextbot2.bots stays empty there. A caller must not
-- change a set inside a loop over it, as GMod's own iterators say. Built by hand, no module.
local Bots = nextbot2.bots
local Player = nextbot2.player
--- What the set of live bots holds in its metatable, so that none of it is a key among the bots.
---@class nextbot2.bots
local Members = getmetatable (Bots).__index

local HOOK_ID = "nextbot2.iterators"

-- What is kept: the NPCs' array, and both's with the two arrays it was made of. nil while stale.
local npcs = nil
local both, bothNPCs, bothBots = nil, nil, nil

local function Stale () npcs = nil end

--- Adds a bot to the live bots, as `base_nextbot2` does as one spawns.
---@param bots table The set of live bots, `nextbot2.bots`.
---@param bot NextBot The bot to add.
---@return nil
function Members.Add (bots, bot)
	rawset (bots, bot, true)
	Stale ()
end

--- Takes a bot out of the live bots, as `base_nextbot2` does as one is removed.
---@param bots table The set of live bots, `nextbot2.bots`.
---@param bot NextBot The bot to take out.
---@return nil
function Members.Remove (bots, bot)
	rawset (bots, bot, nil)
	Stale ()
end

local function NPCs ()
	if npcs then return npcs end
	npcs = {}
	for bot in pairs (Bots) do npcs [#npcs + 1] = bot end
	return npcs
end

--- Walks the live NextBot2 NPCs, the `base_nextbot2` entities in `nextbot2.bots`, as GMod's
--- `ents.Iterator` walks the entities: `for i, bot in nextbot2.NPCIterator () do`. The array is
--- kept until a bot is added or removed, or an entity made or removed. It is the server's alone.
---@return function iterator The iterator `ipairs` returns.
---@return table bots The NPCs, a list in no particular order, which the caller must not change.
---@return number start The control value `0`.
function nextbot2.NPCIterator () return ipairs (NPCs ()) end

--- Walks the bot players NextBot2 drives, those `player.GetNextBots ()` lists, as GMod's
--- `player.Iterator` walks the players: `for i, ply in nextbot2.BotIterator () do`. The array is
--- kept until a bot player starts or stops being driven. It is the server's alone.
---@return function iterator The iterator `ipairs` returns.
---@return table bots The bot players, a list in no particular order, which the caller must not change.
---@return number start The control value `0`.
function nextbot2.BotIterator () return ipairs (Player.Driven ()) end

--- Walks the live NextBot2 NPCs, then the bot players NextBot2 drives: a caller that needs one
--- kind asks `IsPlayer`. The array is kept until either changes. It is the server's alone.
---@return function iterator The iterator `ipairs` returns.
---@return table bots The NPCs, then the bot players, which the caller must not change.
---@return number start The control value `0`.
function nextbot2.Iterator ()
	local npcList, botList = NPCs (), Player.Driven ()
	if not both or bothNPCs ~= npcList or bothBots ~= botList then
		both, bothNPCs, bothBots = {}, npcList, botList
		for i, bot in ipairs (npcList) do both [i] = bot end
		for _, ply in ipairs (botList) do both [#both + 1] = ply end
	end
	return ipairs (both)
end

hook.Add ("OnEntityCreated", HOOK_ID, function () Stale () end)
hook.Add ("EntityRemoved",   HOOK_ID, function (ent)
	if rawget (Bots, ent) then rawset (Bots, ent, nil) end
	Stale ()
end)
