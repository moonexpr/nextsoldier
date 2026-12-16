-- npc_haunted_doll on a client: whether this player sees the doll, decided here every frame
-- with the real view, and the doll drawn frozen for as long as it does. The server is told
-- only "I see it" and "I no longer see it".
include ("shared.lua")

local Rules = ENT.Rules
local Base = baseclass.Get ("base_nextbot2")

local CLASS = "npc_haunted_doll"
local MESSAGE = ENT.SeenMessage
-- The least time between two reports this client sends about one doll.
local REPORT_SPACING = 0.05

-- Whether the local player's view has the doll in it, were the doll standing at `at`: inside
-- the cone round the whole screen and a margin, with a clear line to it.
local function ViewHas (doll, at)
	local view = render.GetViewSetup ()
	local aspect = view.aspect or ScrW () / ScrH ()
	local centre = at + doll:OBBCenter ()
	local half = Rules.ViewHalfAngle (view.fov, aspect, Rules.VIEW_MARGIN)
	if not Rules.InView (view.origin, view.angles:Forward (), centre, half) then return false end
	local trace = util.TraceLine (
		{
			start = view.origin,
			endpos = centre,
			filter = { LocalPlayer (), doll },
			mask = MASK_VISIBLE
		}
	)
	return not trace.Hit
end

-- Tells the server when what this player sees of the doll changes, REPORT_SPACING apart.
function ENT:ReportSeen (seen)
	if seen == (self.DollReported or false) then return end
	local now = RealTime ()
	if now - (self.DollReportedAt or 0) < REPORT_SPACING then return end
	self.DollReported, self.DollReportedAt = seen, now
	net.Start (MESSAGE)
	net.WriteEntity (self)
	net.WriteBool (seen)
	net.SendToServer ()
end

-- Each frame, before anything is drawn: seen, it freezes where it was last drawn; it stays
-- frozen while either that place or where the server has it is in view, so nothing changes on
-- screen; out of view of both, the freeze is dropped.
function ENT:UpdateSeen ()
	local frozen = self.DollFrozen
	local seen
	if self:IsDormant () then
		seen = false
	elseif frozen then
		seen = ViewHas (self, frozen.origin) or ViewHas (self, self:GetPos ())
	else
		seen = ViewHas (self, self.DollDrawnAt or self:GetPos ())
	end
	if seen and not frozen then
		self.DollFrozen =
		{
			origin = self.DollDrawnAt or self:GetPos (),
			angles = self.DollDrawnAngles or self:GetAngles (),
			cycle = self:GetCycle ()
		}
	elseif frozen and not seen then
		self.DollFrozen = nil
		-- the base's smoothing starts afresh from where the server has it
		self.state.smooth = nil
	end
	self:ReportSeen (seen)
end

hook.Add ("PreRender", CLASS, function ()
	for _, doll in ipairs (ents.FindByClass (CLASS)) do
		if doll.UpdateSeen and doll.state then doll:UpdateSeen () end
	end
end)

-- Unseen, it is drawn as any bot on the base, and where it was drawn is remembered. Seen, it
-- is drawn where it froze, whatever the server has done with it since.
function ENT:Draw ()
	local frozen = self.DollFrozen
	if not frozen then
		Base.Draw (self)
		self.DollDrawnAt = self:GetRenderOrigin () or self:GetPos ()
		self.DollDrawnAngles = self:GetRenderAngles () or self:GetAngles ()
		return
	end
	self:SetRenderOrigin (frozen.origin)
	self:SetRenderAngles (frozen.angles)
	self:SetCycle (frozen.cycle)
	self:SetupBones ()
	self:DrawModel ()
end
