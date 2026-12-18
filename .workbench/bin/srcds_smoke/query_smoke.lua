-- ShouldAttack and ShouldPickUp asked of a Lua action by the engine, through their slots in
-- IContextualQuery, checked on a live server. Installed by run_srcds_smoke_linux.sh SERVER SECONDS
-- query_smoke.lua as an addon's lua/autorun/server file, NextBot2 and foundation linked beside it.
-- A NextBot runs QuerySmoke under its root; engine.ProbeQuery (the `probe` build) asks the bot's
-- own intention each query, as the engine's code would, so the intention walks its Behavior and
-- the Behavior its actions: ShouldAttack with the CKnownEntity its vision holds of another bot,
-- ShouldPickUp with an item. The hooks must be called with the entity, where it was last known
-- and the item, and their answers come back as the intention's: yes, no, and an answer that is
-- no QueryResultType as no opinion. Every line starts "[smoke]", kept in data/ns_smoke.txt; a
-- check that fails says "FAIL".

local function Say (...)
	local line = table.concat ({ "[smoke]", ... }, "\t")
	print (line)
	file.Append ("ns_smoke.txt", line .. "\n")
end

local function Fail (...) Say ("FAIL", ...) end

local function Hold (what, got, want)
	Say ("check", what, tostring (got), tostring (want))
	if got ~= want then Fail (what, tostring (got), "not", tostring (want)) end
end

-- A NextBot that stands where it is put and runs whatever the engine holds.
local ENT = {}
ENT.Base = "base_nextbot"
function ENT:Initialize ()
	self:SetModel ("models/player/kleiner.mdl")
	self:SetHealth (1000)
end
function ENT:RunBehaviour ()
	while true do coroutine.yield () end
end
scripted_ents.Register (ENT, "ns_query_bot")

-- What the hooks were told, and what they answer.
local heard, answers = {}, { ShouldAttack = 1, ShouldPickUp = 0 }

local function Spawn (class, at)
	local ent = ents.Create (class)
	ent:SetPos (at)
	ent:Spawn ()
	return ent
end

local function Ask (engine, bot, other, item)
	local Action = nextbot2.behavior.action
	local YES, NO, UNDEFINED = Action.ANSWER_YES, Action.ANSWER_NO, Action.ANSWER_UNDEFINED
	engine.Components (bot)
	bot.vision:AddKnownEntity (other)
	local known = bot.vision:GetKnown (other)
	Say ("known", tostring (known and known.entity), tostring (known and known.pos))

	Hold ("ShouldAttack answered yes", engine.ProbeQuery (bot, "ShouldAttack", other), YES)
	local attack = heard.ShouldAttack or {}
	Hold ("ShouldAttack told the entity",              attack.them,           other)
	Hold ("ShouldAttack told where it was last known", isvector (attack.pos), true)
	if isvector (attack.pos) and known then
		Hold ("ShouldAttack's position is the vision's", attack.pos:DistToSqr (known.pos) < 0.01, true)
	end

	Hold ("ShouldPickUp answered no",   engine.ProbeQuery (bot, "ShouldPickUp", item), NO)
	Hold ("ShouldPickUp told the item", (heard.ShouldPickUp or {}).item,               item)

	answers.ShouldPickUp = 7
	Hold ("an answer no QueryResultType is no opinion", engine.ProbeQuery (bot, "ShouldPickUp", item), UNDEFINED)
	answers.ShouldAttack = nil
	Hold ("nil is no opinion", engine.ProbeQuery (bot, "ShouldAttack", other), UNDEFINED)

	bot.vision:ForgetEntity (other)
	local ok, why = pcall (engine.ProbeQuery, bot, "ShouldAttack", other)
	Say ("unknown refused", tostring (not ok), tostring (why))
	if ok then Fail ("ShouldAttack asked of an entity the vision does not know") end

	Say ("asked", tostring (heard.count))
	engine.End (bot)
	local panics, dropped = engine.DrainPanicPool ()
	Say ("done", "panics", util.TableToJSON (panics or {}), tostring (dropped))
end

local function Run ()
	local engine = nextbot2 and nextbot2.engine
	if not engine or engine.refused then
		Fail ("no nextbot2.engine", tostring (engine and engine.refused))
		return
	end
	if not engine.ProbeQuery then
		Fail ("no engine.ProbeQuery: not the probe build")
		return
	end
	local QuerySmoke = nextbot2.behavior.action.Extend ("QuerySmoke")
	function QuerySmoke:ShouldAttack (me, them, pos)
		heard.ShouldAttack = { them = them, pos = pos }
		heard.count = (heard.count or 0) + 1
		Say ("heard", "ShouldAttack", tostring (me), tostring (them), tostring (pos))
		return answers.ShouldAttack
	end
	function QuerySmoke:ShouldPickUp (me, item)
		heard.ShouldPickUp = { item = item }
		heard.count = (heard.count or 0) + 1
		Say ("heard", "ShouldPickUp", tostring (me), tostring (item))
		return answers.ShouldPickUp
	end
	local origin = Vector (0, 0, 0)
	local spawns = ents.FindByClass ("info_player_start")
	if spawns [1] then origin = spawns [1]:GetPos () end
	local bot = Spawn ("ns_query_bot", origin + Vector (0, 0, 10))
	local other = Spawn ("ns_query_bot", origin + Vector (200, 0, 10))
	local item = Spawn ("item_healthvial", origin + Vector (0, 100, 10))
	-- a bot takes an action once it has started (its BehaveStart): a tick after its spawn
	timer.Simple (1, function ()
		local ok, err = pcall (engine.Insert, bot, QuerySmoke:New (), bot)
		if not ok then Fail ("Insert", tostring (err)) return end
		timer.Simple (1, function ()
			local names = {}
			for _, frame in ipairs (engine.Stack (bot) or {}) do names [#names + 1] = frame.name end
			Say ("stack", table.concat (names, " > "))
			local asked, why = pcall (Ask, engine, bot, other, item)
			if not asked then Fail ("ask", tostring (why)) end
		end)
	end)
end

file.Write ("ns_smoke.txt", "")
Say ("autorun")
hook.Add ("InitPostEntity", "ns_query_smoke", function () timer.Simple (3, function ()
	local ok, err = pcall (Run)
	if not ok then Fail ("run", err) end
end) end)
