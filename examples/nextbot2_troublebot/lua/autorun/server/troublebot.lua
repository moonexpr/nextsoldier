-- The TTT example bot's place in the game: a console command that adds one, and the game's
-- hooks its class wants to hear of that NextBot2 does not pass on itself.
local CLASS = "player_troublebot"

-- Calls fn (inputController, bot) for every live bot player of the class.
local function EachBot (fn)
	for _, bot in nextbot2.player.Iterator () do
		if nextbot2.player.Of (bot) == CLASS then fn (nextbot2.player.InputController (bot), bot) end
	end
end

-- Every bot player hears of every kill: one that saw the killer remembers them.
hook.Add ("PlayerDeath", "troublebot", function (victim, inflictor, attacker)
	EachBot (function (inputController, bot) inputController:OnPlayerKilled (bot, victim, attacker) end)
end)

-- TTT's own hook: a round begins, and nobody is a suspect.
hook.Add ("TTTBeginRound", "troublebot", function ()
	EachBot (function (inputController, bot) inputController:OnRoundBegin (bot) end)
end)

concommand.Add ("troublebot_add", function (ply, _, args)
	if IsValid (ply) and not ply:IsSuperAdmin () then return end
	local bot, why = nextbot2.player.Create (CLASS, args [1] or "TTT Bot")
	local said = bot and (bot:Nick () .. " is in the game") or why
	if IsValid (ply) then
		ply:PrintMessage (HUD_PRINTCONSOLE, "troublebot_add: " .. said)
	else
		print ("troublebot_add: " .. said)
	end
end, nil, "Adds a TTT example bot: troublebot_add [name]")
