-- nextbot2.npc, the live NextBot2 NPCs: a weak set sh_init.lua makes on both realms, whose members
-- this file sets on the server, where the NPCs are. Add and Remove keep it and Iterator walks it, as
-- GMod's ents.Iterator walks the entities: ipairs over an array kept until the set changes, so a
-- loop builds no table. They are read through the set's metatable, so they are no keys among the
-- NPCs. nextbot2.Iterator walks the NPCs, then the bot players nextbot2.player drives
-- (nextbot2.player.Iterator). A weak set loses an entry with no notice, so what is kept is dropped
-- by Add and Remove and by the hooks OnEntityCreated and EntityRemoved, which also takes a removed
-- entity out of the set: a kept array never hands out a removed one. The server's alone: clients
-- make no NPC, and nextbot2.npc stays empty there. A caller must not change a set inside a loop over
-- it, as GMod's own iterators say. Built by hand, no module.
local NPC = nextbot2.npc
local Player = nextbot2.player
--- What the set of live NPCs holds in its metatable, so that none of it is a key among the NPCs.
---@class nextbot2.npc
local Members = getmetatable (NPC).__index

local HOOK_ID = "nextsoldier/nextbot2/stale-npc-list"

-- What is kept: the NPCs' array, and both's with the two arrays it was made of. nil while stale.
local npcs = nil
local both, bothNPCs, bothBots = nil, nil, nil

local function Stale () npcs = nil end

--- Adds an NPC to the live NPCs, as `base_nextbot2` does as one spawns.
---@param set table `nextbot2.npc`.
---@param bot NextBot The NPC.
---@return nil
function Members.Add (set, bot)
	rawset (set, bot, true)
	Stale ()
end

--- Takes an NPC out of the live NPCs, as `base_nextbot2` does as one is removed.
---@param set table `nextbot2.npc`.
---@param bot NextBot The NPC.
---@return nil
function Members.Remove (set, bot)
	rawset (set, bot, nil)
	Stale ()
end

local function NPCs ()
	if npcs then return npcs end
	npcs = {}
	for bot in pairs (NPC) do npcs [#npcs + 1] = bot end
	return npcs
end

--- Walks the live NextBot2 NPCs, the `base_nextbot2` entities in `nextbot2.npc`, as GMod's
--- `ents.Iterator` walks the entities: `for i, bot in nextbot2.npc.Iterator () do`. The array is
--- kept until an NPC is added or removed, or an entity made or removed. The server's alone.
---@return function iterator `ipairs`' own.
---@return table bots The NPCs, a list in no particular order, which the caller must not change.
---@return number start `0`.
function Members.Iterator () return ipairs (NPCs ()) end

--- Walks the live NextBot2 NPCs, then the bot players NextBot2 drives: a caller that needs one
--- kind asks `IsPlayer`. The array is kept until either changes. The server's alone.
---@return function iterator `ipairs`' own.
---@return table bots The NPCs, then the bot players, which the caller must not change.
---@return number start `0`.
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
	if rawget (NPC, ent) then rawset (NPC, ent, nil) end
	Stale ()
end)
