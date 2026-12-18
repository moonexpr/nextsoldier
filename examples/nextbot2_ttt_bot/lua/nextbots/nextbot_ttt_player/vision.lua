-- nextbot_ttt_player's eyes: what it sees, whom it suspects, and the enemy it chooses. Included
-- by the class's init.lua, so BOT is the class here too.

-- Half its field of view, as a cosine: what lies within 60 degrees of where it looks.
local VIEW_DOT = 0.5
-- How near another player must be, with a clear line, to witness what happens to someone.
local WITNESS_RANGE = 800

-- Whether a player is in the round: alive, and no spectator.
function BOT:IsInRound (me, ply)
	return ply:Alive () and (not ply.IsTerror or ply:IsTerror ())
end

-- Whether it sees an entity: within its field of view, with a clear line to it.
function BOT:CanSee (me, ent)
	local toward = (ent:WorldSpaceCenter () - me:EyePos ()):GetNormalized ()
	return me:GetAimVector ():Dot (toward) >= VIEW_DOT and me:Visible (ent)
end

-- It saw this player kill, or was attacked by them: an enemy until the round is over.
function BOT:Suspect (me, ply) self.state.ttt.suspects [ply] = true end

local function IsTraitor (ply)
	return ply.GetRole ~= nil and ply:GetRole () == ROLE_TRAITOR
end

-- Whether anyone but the bot player would see what happens to ply.
function BOT:HasWitness (me, ply)
	for _, other in player.Iterator () do
		if other ~= me and other ~= ply and self:IsInRound (me, other)
			and other:GetPos ():Distance (ply:GetPos ()) <= WITNESS_RANGE and other:Visible (ply) then
			return true
		end
	end
	return false
end

-- The player it should fight now, or nil: the nearest suspect it sees, or, to a traitor, the
-- nearest player it sees whom nobody else would see die. Traitors leave each other alone, and
-- nobody is fought outside a round under way.
function BOT:GetEnemy (me)
	if GetRoundState and GetRoundState () ~= ROUND_ACTIVE then return nil end
	local traitor, suspects = IsTraitor (me), self.state.ttt.suspects
	local suspect, loner
	local suspectRange, lonerRange = math.huge, math.huge
	for _, ply in player.Iterator () do
		local ally = traitor and IsTraitor (ply)
		if ply ~= me and not ally and self:IsInRound (me, ply) and self:CanSee (me, ply) then
			local range = me:GetPos ():Distance (ply:GetPos ())
			if suspects [ply] then
				if range < suspectRange then suspect, suspectRange = ply, range end
			elseif traitor and range < lonerRange and not self:HasWitness (me, ply) then
				loner, lonerRange = ply, range
			end
		end
	end
	return suspect or loner
end
