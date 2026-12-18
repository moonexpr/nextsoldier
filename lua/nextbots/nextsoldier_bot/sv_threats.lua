-- How much of a threat an enemy is to a soldier bot player and to its teammates (nextsoldier.behavior.danger,
-- L4D2's two tiers), judged on what its vision knows and the server knows of the two bodies: how far
-- apart they are, whether the enemy is roused (moving at a run, or looking at any of the squad),
-- whether it looks at the one judged (within FACING_COS of its view), whether that one has a clear
-- line to it, and how many other enemies the soldier recognizes within Danger.PACK_RANGE of it, its
-- pack. Returns its Extend (Port), which gives a port class the judgement (ThreatTier): a soldier
-- that fires only while its contact is some danger to it or to a teammate leaves alone an enemy far
-- off with its back turned.
local Danger = nextsoldier.behavior.danger
local Noise = nextbot2.body.noise

-- An enemy looks at a body within this of its view (the cosine of 60 degrees, L4D2's IsLookingAt).
local FACING_COS = 0.5

-- Where ent stands, as a Vector.
local function At (ent) return ent:GetPos () end

-- Whether enemy looks at a body at pos.
local function Facing (enemy, pos)
	local to = pos - At (enemy)
	if to:LengthSqr () == 0 then return true end
	return enemy:EyeAngles ():Forward ():Dot (to:GetNormalized ()) > FACING_COS
end

local Part = {}

--- Gives a port class the threat judgement.
---@param Port table The port class.
---@return table Port The port class.
function Part.Extend (Port)
	-- The other enemies it knows of within Danger.PACK_RANGE of contact.
	function Port:PackNear (contact)
		local count, now = 0, self:Now ()
		for _, other in ipairs (ents.FindInSphere (At (contact), Danger.PACK_RANGE)) do
			if other ~= contact and other ~= self.ent and self.vision:Recognized (other, now) then count = count + 1 end
		end
		return count
	end

	-- Whether contact is roused: running, or looking at the soldier or any teammate.
	function Port:ContactAlert (contact)
		if contact:GetVelocity ():Length2D () >= Noise.RUN_SPEED then return true end
		if Facing (contact, At (self.ent)) then return true end
		for _, teammate in ipairs (self:LegsTeammates ()) do
			if teammate.ent and Facing (contact, At (teammate.ent)) then return true end
		end
		return false
	end

	-- What contact is to a body at pos with a clear line to it or not (Danger.Rate's threat).
	function Port:ThreatTo (contact, pos, lineClear, alert, packNear)
		return
		{
			range = pos:Distance (At (contact)),
			alert = alert,
			facing = Facing (contact, pos),
			lineClear = lineClear,
			boss = false,
			packNear = packNear
		}
	end

	-- The worst of what contact is to the soldier and to each of its teammates (Danger.TIER).
	function Port:ThreatTier (contact)
		local alert, packNear = self:ContactAlert (contact), self:PackNear (contact)
		local tiers = { Danger.Rate (self:ThreatTo (contact, At (self.ent), self.vision:Visible (contact), alert, packNear)) }
		for _, teammate in ipairs (self:LegsTeammates ()) do
			local ent = teammate.ent
			if ent then
				local clear = ent:IsLineOfSightClear (contact)
				tiers [#tiers + 1] = Danger.Rate (self:ThreatTo (contact, At (ent), clear, alert, packNear))
			end
		end
		return Danger.Worst (tiers)
	end

	return Port
end

return Part
