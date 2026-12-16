# Creating an NPC: a haunted doll

This guide builds `npc_haunted_doll`: a doll that comes for a player only while nobody is
looking at it. It is a complete addon in the repository, at
`examples/nextbot2_haunted_doll/`, which you can copy into `garrysmod/addons/`. Every
listing on this page is quoted from those files.

!!! warning "Not yet run in game"
    This example has **not been run in Garry's Mod**. Its rules are tested under LuaJIT
    (`luajit tests/lua/haunted_doll_rules_test.lua`, 37 tests), and every file compiles,
    but the entity, its sounds, its movement and its behaviour under network delay have not
    been checked on a server. The latency behaviour in particular needs a live check with
    artificial lag (`net_fakelag`) and two clients. Treat what follows as a design with
    code, not as a demonstration.

It needs the NextBot2 binary module (`gmsv_nextbot2`), as every `base_nextbot2` entity does,
and a map with a nav mesh.

## What it does

The doll has four phases. Each is one [action](../nextbot2/action.md).

| Phase | What the doll does | Leaves it when |
|---|---|---|
| **Stalking** (first) | Teleports to a hiding place 1000 to 2500 units from its prey and makes a sound. While it is watched it holds still and its sound fades; it vanishes to another hiding place once a random cooldown is out, or at once when the watcher looks away | A hiding place goes unnoticed for 8 seconds: **Approaching** |
| **Approaching** | Runs at its prey along the nav mesh, fast, with a roach's footsteps every few seconds, and stops dead the instant anyone looks at it | Within 100 units and looked at: **Retreating**. Within 50 units and never noticed: **Attacking** |
| **Attacking** | Takes half the health its prey has, with a crack and a squeal | A second later: **Retreating** |
| **Retreating** | Holds still while watched, teleports away when it is not (or after the watched cooldown), then rests | Its rest is over: **Stalking** |

The last 100 units are the *critical step*: from there in, being noticed sends the doll
away, and only getting from 100 to 50 unnoticed lets it strike.

Three things the specification left open were decided this way; change them in the rules
if you want otherwise:

- **"Noticed"** means a player looked at the doll (below) within `NOTICE_WINDOW` seconds of
  it arriving at a hiding place. Noticed, it keeps relocating; unnoticed, it comes.
- **After attacking** the doll retreats and starts over.
- **Its prey** is the nearest living player; *anyone* looking at it counts as watching.

## The files

```
examples/nextbot2_haunted_doll/
    addon.json
    lua/haunted_doll/rules.lua               the rules: plain Lua, no GMod in it
    lua/entities/npc_haunted_doll/shared.lua what it is
    lua/entities/npc_haunted_doll/init.lua   the server: its phases and what they ask of it
    lua/entities/npc_haunted_doll/cl_init.lua the client: seeing it, and drawing it frozen
tests/lua/haunted_doll_rules_test.lua        the rules' tests
```

The split matters. Everything that is arithmetic or a decision lives in `rules.lua`, which
touches no GMod function, so it can be tested without the game and is the same code on the
server and on clients. The entity files only gather the game's values, hand them to the
rules, and carry out the answer.

## Step 1: the entity

`shared.lua` says what the doll is. It derives from `base_nextbot2` and sets only the
profile values it changes:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/shared.lua -->

```lua
ENT.Base = "base_nextbot2"
ENT.Type = "nextbot"
ENT.PrintName = "Haunted Doll"
ENT.Category = "NextBot2 examples"
ENT.Spawnable = true

ENT.Rules = include ("haunted_doll/rules.lua")

-- The profile: only what the doll changes of base_nextbot2's.
ENT.NextBotDefaults = { SpawnHealth = 1000, RagdollOnDeath = false }
ENT.LocomotionDefaults =
{
	WalkSpeed = ENT.Rules.APPROACH_SPEED,
	RunSpeed = ENT.Rules.APPROACH_SPEED,
	ClimbLedges = false,
	SprintJumps = false,
	PassBeside = false
}
ENT.BodyDefaults =
{
	Model = "models/maxofs2d/companion_doll.mdl",
	CollisionBounds = Vector (8, 8, 24)
}

-- It needs no eyes of its own: who looks at it is asked of the players, not of a vision.
ENT.Cut = { vision = true }

-- The net message a client says "I see it" or "I no longer see it" in: the doll, and a boolean.
ENT.SeenMessage = "haunted_doll.seen"
```

Two lines deserve a word:

- `ENT.Cut = { vision = true }` [cuts a component](../nextbot2/components.md). The doll
  never looks for enemies itself: the question is who looks at *it*. Cutting its vision
  leaves a stand-in that does nothing.
- `CollisionBounds` is half the hull's width and its height. The doll is small; a small
  hull also lets the path search take it through gaps a player-sized bot could not use.

## Step 2: the tunables

Every number is a named constant at the top of `rules.lua`:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/haunted_doll/rules.lua -->

```lua
-- Stalking: how far from its prey it hides, and how long a new hiding place has to be noticed.
Rules.STALK_MIN, Rules.STALK_MAX = 1000, 2500
Rules.NOTICE_WINDOW = 8

-- Watched, it holds still this long (drawn between the two) before it vanishes.
Rules.WATCHED_COOLDOWN_MIN, Rules.WATCHED_COOLDOWN_MAX = 4, 9

-- Approaching: how fast its bursts are, in units a second, and how often it is heard.
Rules.APPROACH_SPEED = 420
Rules.WALK_SOUND_MIN, Rules.WALK_SOUND_MAX = 2, 4

-- The critical step: from CRITICAL_RANGE in it must not be noticed; at ATTACK_RANGE it strikes.
Rules.CRITICAL_RANGE, Rules.ATTACK_RANGE = 100, 50

-- Its blow takes this share of the health its prey has, and it gloats this long after.
Rules.ATTACK_SHARE = 0.5
Rules.ATTACK_PAUSE = 1

-- Retreating: how long it stays away before it stalks again.
Rules.RETREAT_COOLDOWN_MIN, Rules.RETREAT_COOLDOWN_MAX = 6, 12

-- Looked at: degrees added round a view, so the doll stops just before it comes on screen.
Rules.VIEW_MARGIN = 8
-- The server does not know a player's screen: it takes the widest common one.
Rules.SERVER_ASPECT = 16 / 9

-- Latency. The server keeps HISTORY_SPAN seconds of where the doll was; a player sees the
-- doll DRAW_DELAY behind what its client last heard (base_nextbot2's smoothing: DELAY in its
-- body/cl_smooth.lua); a doll found to have moved more than REWIND_TOLERANCE since a player
-- began seeing it is put back; and a player's claim to see it is believed when the server's own
-- test agrees within CLAIM_MARGIN degrees more.
Rules.HISTORY_SPAN = 1
Rules.DRAW_DELAY = 0.15
Rules.REWIND_TOLERANCE = 16
Rules.CLAIM_MARGIN = 15

-- Reports: a client sends two at least REPORT_SPACING apart, and says "I see it" again every
-- REPORT_REPEAT while it does, so one refused or lost is made good; the server hears up to
-- REPORTS_A_SECOND from one player, more than that sends, since a network bunches them.
Rules.REPORT_SPACING = 0.05
Rules.REPORT_REPEAT = 0.25
Rules.REPORTS_A_SECOND = 40
```

## Step 3: "looked at"

A player is **looking at** the doll when both of these hold:

1. The doll's centre is inside a **cone** round the player's view direction.
2. A **line trace** from the player's eye to the doll's centre hits nothing
   (`MASK_VISIBLE`, ignoring the player and the doll).

The cone is deliberately generous. A screen is a rectangle, and its corners are farther
from the centre of the view than its sides, so the cone's half angle is taken out to the
corners, and `VIEW_MARGIN` degrees are added so that the doll stops just *before* it
comes on screen:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/haunted_doll/rules.lua -->

```lua
function Rules.InView (eye, forward, point, halfAngle)
	local dx, dy, dz = point.x - eye.x, point.y - eye.y, point.z - eye.z
	local length = math.sqrt (dx * dx + dy * dy + dz * dz)
	if length == 0 then return true end
	local dot = (dx * forward.x + dy * forward.y + dz * forward.z) / length
	return dot >= math.cos (math.rad (halfAngle))
end

-- The half angle of the cone round a whole view: out to its corners, which lie farther from
-- its centre than its sides, plus a margin. horizontalFov is the view's true width in degrees
-- and aspect its width over its height.
function Rules.ViewHalfAngle (horizontalFov, aspect, margin)
	local across = math.tan (math.rad (horizontalFov) / 2)
	local up = across / aspect
	return math.deg (math.atan (math.sqrt (across * across + up * up))) + margin
end
```

The server and the client use the same two functions with different inputs. A client knows
its real view (`render.GetViewSetup ()`: origin, angles, field of view, aspect). The server
knows only the player's eye position, aim vector and `GetFOV ()`, which is a 4:3 figure, so
it assumes the widest common screen (`SERVER_ASPECT`, 16:9) to err on the side of "seen".

On the server:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
local function ViewHalfAngle (ply)
	local fov = Rules.WidescreenFov (ply:GetFOV (), Rules.SERVER_ASPECT)
	return Rules.ViewHalfAngle (fov, Rules.SERVER_ASPECT, Rules.VIEW_MARGIN)
end

-- Whether nothing that blocks sight lies between an eye and a point.
function ENT:ClearLine (eye, point, ply)
	local trace = util.TraceLine ({ start = eye, endpos = point, filter = { ply, self }, mask = MASK_VISIBLE })
	return not trace.Hit
end

-- The server's own test: whether ply looks at the doll, its view widened by margin degrees.
function ENT:SeenBy (ply, margin)
	local eye, centre = ply:EyePos (), self:WorldSpaceCenter ()
	if not Rules.InView (eye, ply:GetAimVector (), centre, ViewHalfAngle (ply) + margin) then return false end
	return self:ClearLine (eye, centre, ply)
end
```

## Step 4: the phases as rules

What follows each phase is one pure function. It is given the phase and a small table
describing the situation, and answers the next phase or `nil` to stay:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/haunted_doll/rules.lua -->

```lua
local NEXT =
{
	-- a hiding place nobody noticed in time: it comes
	[PHASE.STALKING] = function (situation)
		if situation.unnoticed then return PHASE.APPROACHING end
	end,
	-- noticed inside the gap, it flees; through the gap unnoticed, it strikes
	[PHASE.APPROACHING] = function (situation)
		if situation.watched then
			if situation.distance <= Rules.CRITICAL_RANGE then return PHASE.RETREATING end
		elseif situation.distance <= Rules.ATTACK_RANGE then
			return PHASE.ATTACKING
		end
	end,
	[PHASE.ATTACKING] = function (situation)
		if situation.struck then return PHASE.RETREATING end
	end,
	[PHASE.RETREATING] = function (situation)
		if situation.rested then return PHASE.STALKING end
	end
}

-- The phase that follows `phase` in this situation, or nil to stay in it.
function Rules.Next (phase, situation)
	local rule = NEXT [phase]
	if not rule then error ("the doll has no phase " .. tostring (phase), 2) end
	return rule (situation)
end

-- It moves only to approach, and only unwatched.
function Rules.MayMove (phase, watched)
	return phase == PHASE.APPROACHING and not watched
end

-- It teleports unwatched, or once it has been watched for its cooldown (now at vanishAt).
function Rules.MayTeleport (watched, now, vanishAt)
	return not watched or now >= vanishAt
end
```

Because these are plain functions, the transitions the specification asks for are each a
test, written before the code:

<!-- reference: quote tests/lua/haunted_doll_rules_test.lua -->

```lua
Test ("test_approaching_watched_in_the_gap_retreats", function ()
	assert (Rules.Next (PHASE.APPROACHING, { watched = true, distance = Rules.CRITICAL_RANGE }) == PHASE.RETREATING)
	assert (Rules.Next (PHASE.APPROACHING, { watched = true, distance = Rules.ATTACK_RANGE - 1 }) == PHASE.RETREATING)
end)

Test ("test_approaching_unwatched_in_the_gap_keeps_coming", function ()
	local inGap = (Rules.CRITICAL_RANGE + Rules.ATTACK_RANGE) / 2
	assert (Rules.Next (PHASE.APPROACHING, { watched = false, distance = inGap }) == nil)
end)

Test ("test_approaching_unwatched_through_the_gap_attacks", function ()
	assert (Rules.Next (PHASE.APPROACHING, { watched = false, distance = Rules.ATTACK_RANGE }) == PHASE.ATTACKING)
end)
```

## Step 5: the phases as actions

In `init.lua` each phase is an action class. `Action.Extend` registers it under a name;
`Enter` changes from one to another with a reason the debug layer will show:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
local Stalking = Action.Extend ("HauntedDollStalking")
local Approaching = Action.Extend ("HauntedDollApproaching")
local Retreating = Action.Extend ("HauntedDollRetreating")
local Attacking = Action.Extend ("HauntedDollAttacking")

local ACTIONS =
{
	[PHASE.STALKING] = Stalking,
	[PHASE.APPROACHING] = Approaching,
	[PHASE.RETREATING] = Retreating,
	[PHASE.ATTACKING] = Attacking
}

local function Enter (action, phase, reason)
	return action:ChangeTo (ACTIONS [phase]:New (), reason)
end

local function WatchedCooldown ()
	return Rules.Cooldown (Rules.WATCHED_COOLDOWN_MIN, Rules.WATCHED_COOLDOWN_MAX, math.random ())
end
```

The entity names its first action. The base puts it under the bot's root action and the
engine starts it:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:InitialAction ()
	return action_registry.New ("HauntedDollStalking")
end
```

### Approaching

The shortest phase to read, and the heart of the doll. Each update it asks who its prey is
and whether it is watched, asks the rules what follows, and otherwise either halts or
keeps chasing:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function Approaching:OnStart (me)
	me:FadeStalkSound ()
	self.nextStep = 0
	return self:Continue ()
end

function Approaching:Update (me, interval)
	local prey, now = me:Prey (), CurTime ()
	if not prey then return Enter (self, PHASE.RETREATING, "Nobody to haunt") end
	local watched = me:IsWatched ()
	local nextPhase = Rules.Next (PHASE.APPROACHING, { watched = watched, distance = me:GetRangeTo (prey) })
	if nextPhase then
		return Enter (self, nextPhase, watched and "Noticed in the last step" or "Reached them unnoticed")
	end
	if not Rules.MayMove (PHASE.APPROACHING, watched) then
		me:Halt ()
		return self:Continue ()
	end
	if me:ChasePath (prey) == "unreachable" then return Enter (self, PHASE.RETREATING, "No way to them") end
	if now >= self.nextStep then
		me:StepSound ()
		self.nextStep = now + Rules.Cooldown (Rules.WALK_SOUND_MIN, Rules.WALK_SOUND_MAX, math.random ())
	end
	return self:Continue ()
end
```

`me:ChasePath (prey)` is [`base_nextbot2`'s movement tool](../nextbot2/base-nextbot2.md#movement)
for a moving target: called every update, it plans, replans and walks. The doll's speed is
its profile's (`WalkSpeed` and `RunSpeed` are both `APPROACH_SPEED`). Stopping is
`me:Halt ()`, which removes its momentum and holds its path:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:Halt ()
	self.loco:SetVelocity (vector_origin)
	self:HoldStill (0.1)
end
```

### Stalking

Stalking is the longest. It starts unsettled; `Settle` teleports to a hiding place and
starts a sound; then each update is one of three cases: watched, just looked away from, or
still unnoticed.

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function Stalking:OnStart (me)
	self.settled = false
	self.vanishAt = CurTime () + WatchedCooldown ()
	return self:Continue ()
end

-- To a new hiding place, where it has NOTICE_WINDOW to be noticed.
function Stalking:Settle (me, prey, now, watched)
	if not me:Hide (prey, watched) then return end
	me:StartStalkSound ()
	self.settled, self.noticed, self.vanishAt = true, false, nil
	self.noticeBy = now + Rules.NOTICE_WINDOW
end

function Stalking:Update (me, interval)
	local prey, now = me:Prey (), CurTime ()
	if not prey then return self:Continue () end
	local watched = me:IsWatched ()
	if not self.settled then
		if Rules.MayTeleport (watched, now, self.vanishAt) then self:Settle (me, prey, now, watched) end
		return self:Continue ()
	end
	if watched then
		-- noticed: its sound fades, it holds, and it vanishes only once its cooldown is out
		me:FadeStalkSound ()
		self.noticed = true
		self.vanishAt = self.vanishAt or now + WatchedCooldown ()
		if Rules.MayTeleport (true, now, self.vanishAt) then self:Settle (me, prey, now, true) end
		return self:Continue ()
	end
	if self.noticed then
		-- noticed, and now looked away from: off to another hiding place, unseen
		self:Settle (me, prey, now, false)
		return self:Continue ()
	end
	local nextPhase = Rules.Next (PHASE.STALKING, { unnoticed = now >= self.noticeBy })
	if nextPhase then return Enter (self, nextPhase, "Nobody noticed where it went") end
	return self:Continue ()
end
```

The stalk sound is a random file from `ambient/chatter/`, listed from the game's content as
the file loads, played as a `CSoundPatch` so that it can fade (`FadeOut`) when the doll is
looked at.

### Retreating and attacking

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function Retreating:OnStart (me)
	me:Halt ()
	self.vanishAt = CurTime () + WatchedCooldown ()
	self.restUntil = nil
	return self:Continue ()
end

function Retreating:Update (me, interval)
	local now = CurTime ()
	if not self.restUntil then
		me:Halt ()
		local prey, watched = me:Prey (), me:IsWatched ()
		if prey and Rules.MayTeleport (watched, now, self.vanishAt) and me:Hide (prey, watched) then
			self.restUntil = now + Rules.Cooldown (Rules.RETREAT_COOLDOWN_MIN, Rules.RETREAT_COOLDOWN_MAX, math.random ())
		end
		return self:Continue ()
	end
	local nextPhase = Rules.Next (PHASE.RETREATING, { rested = now >= self.restUntil })
	if nextPhase then return Enter (self, nextPhase, "Rested") end
	return self:Continue ()
end

-- Attacking: one blow, a moment over its prey, and away.

function Attacking:OnStart (me)
	local prey = me:Prey ()
	if prey then me:Strike (prey) end
	self.doneAt = CurTime () + Rules.ATTACK_PAUSE
	return self:Continue ()
end

function Attacking:Update (me, interval)
	me:Halt ()
	local nextPhase = Rules.Next (PHASE.ATTACKING, { struck = CurTime () >= self.doneAt })
	if nextPhase then return Enter (self, nextPhase, "Struck") end
	return self:Continue ()
end
```

## Step 6: hiding places

A hiding place is a spot of the nav mesh that is in the stalking band (1000 to 2500 units
from the prey) and **out of the prey's line of sight**: a trace from the prey's eyes to
just above the spot must hit something. Being merely behind the player is not hiding.

The candidates are each nearby nav area's own hiding spots (`CNavArea:GetHidingSpots ()`,
which the nav mesh generator marks in corners and behind cover), or its centre when it has
none. Up to `HIDE_TRIES` of them are traced, in random order:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:HidingPlace (prey)
	local from, eye = prey:GetPos (), prey:EyePos ()
	local spots = {}
	for _, area in ipairs (navmesh.Find (from, Rules.STALK_MAX, HIDE_STEP, HIDE_STEP)) do
		local places = area:GetHidingSpots ()
		if #places == 0 then places = { area:GetCenter () } end
		for _, spot in ipairs (places) do
			if Rules.InStalkBand (spot:Distance (from)) then spots [#spots + 1] = spot end
		end
	end
	for _ = 1, math.min (HIDE_TRIES, #spots) do
		local spot = table.remove (spots, math.random (#spots))
		if not self:ClearLine (eye, spot + HIDE_HEIGHT, prey) then return spot end
	end
	return nil
end
```

## Never seen moving: latency

The rule the doll lives by is that **no player ever sees it move**. On a network that is
harder than it sounds, for two reasons:

- The server learns that a player turned their head one latency *late*. In that time the
  doll, at 420 units a second, has kept running: 42 units at 100 ms.
- A client draws a bot a little in the *past* (`base_nextbot2` smooths its movement by
  drawing it 150 ms behind), so what the player sees is not where the server has the doll now.

The server alone cannot close that gap, so the work is split in two, along one line: **the
client decides what it draws; the server decides where the doll is.** The client is never
trusted with a position.

### 1. The client freezes its own drawing, at once

Every frame, before anything is drawn, the client tests whether its own view has the doll
in it, using the real render view. The moment it does, it remembers where the doll was
last drawn and keeps drawing it there:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/cl_init.lua -->

```lua
function ENT:UpdateSeen ()
	local vanished, current = self:GetNW2Int (self.VanishedKey, 0), self:GetNetworkOrigin ()
	local frozen = self.DollFrozen
	if frozen and Rules.HasVanished (frozen.vanished, vanished, frozen.origin, current) then
		self:Unfreeze ()
		frozen = nil
	end
	local origin, angles = self:ShownAt ()
	local seen
	if self:IsDormant () then
		seen = false
	elseif frozen then
		seen = ViewHas (self, frozen.origin) or ViewHas (self, current)
	else
		seen = ViewHas (self, origin)
	end
	if seen and not frozen then
		self.DollFrozen =
		{
			origin = origin,
			angles = angles,
			cycle = self:GetCycle (),
			vanished = vanished
		}
	elseif frozen and not seen then
		self:Unfreeze ()
	end
	self:ReportSeen (seen)
end
```

Drawing frozen is done by overriding where the entity renders: `SetRenderOrigin` and
`SetRenderAngles` with the frozen values, and `SetCycle` to hold its animation frame. These
change only how this client draws the entity; they move nothing, so later movement arriving
from the server is simply not shown.

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/cl_init.lua -->

```lua
function ENT:Draw ()
	local frozen = self.DollFrozen
	if not frozen then
		Base.Draw (self)
		self.DollDrawn =
		{
			frame = FrameNumber (),
			origin = self:GetRenderOrigin () or self:GetPos (),
			angles = self:GetRenderAngles () or self:GetAngles ()
		}
		return
	end
	self:SetRenderOrigin (frozen.origin)
	self:SetRenderAngles (frozen.angles)
	self:SetCycle (frozen.cycle)
	self:SetupBones ()
	self:DrawModel ()
end
```

The freeze is kept while *either* the frozen place *or* the place the server has the doll
is in view, and dropped only when both are out of view. So the jump from where it was drawn
to where it really is always happens off screen.

"Where it was last drawn" holds only for the frame before. A doll that was off screen has
moved since it was last drawn, so one coming into view is frozen where the server has it
(`ShownAt`), not at a place it left.

The one exception is a doll that vanishes in plain view ([teleports](#5-teleports)). The
server counts those in an NW2 variable; when the count and the doll's place have both
changed, the client drops the freeze at once, or it would go on drawing a doll that has gone.

### 2. The client tells the server only that it sees it

The message carries the doll and one boolean. It is sent when the answer changes, at most
once every `REPORT_SPACING` seconds, and "I see it" is said again every `REPORT_REPEAT`
seconds while it stays true, so that a claim the server refused at the edge of a turn is made
again:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/cl_init.lua -->

```lua
function ENT:ReportSeen (seen)
	local changed = seen ~= (self.DollReported or false)
	if not (changed or seen) then return end
	local now = RealTime ()
	local spacing = changed and Rules.REPORT_SPACING or Rules.REPORT_REPEAT
	if now - (self.DollReportedAt or 0) < spacing then return end
	self.DollReported, self.DollReportedAt = seen, now
	net.Start (MESSAGE)
	net.WriteEntity (self)
	net.WriteBool (seen)
	net.SendToServer ()
end
```

There is no position and no time in it. Anything the client could say about *where* or
*when* is something the server can work out from its own records, and a number the server
works out cannot be a lie.

### 3. The server works out the rest

The server records where the doll is every tick, keeping the last second:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:Think ()
	local doll = self.state and self.state.doll
	if doll then doll.history:Record (CurTime (), self:GetPos ()) end
	return Base.Think (self)
end
```

When a report arrives, the server places it in time itself: the player began seeing the
doll roughly its latency ago, plus `DRAW_DELAY`, the delay its client draws behind. This is
the reckoning lag compensation uses. It then looks up where the doll was at that moment in
its own history:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/haunted_doll/rules.lua -->

```lua
function Rules.SeenSince (now, latency, delay) return now - latency - delay end

-- Where the doll must be put back to, for a player seeing it since `since`: where it was then,
-- when it has moved more than tolerance from there to current; nil when it has not (it only
-- stops), or nothing is held.
function Rules.Rewind (history, since, current, tolerance)
	local held = history:At (since)
	if not held then return nil end
	if Rules.Distance (held, current) <= tolerance then return nil end
	return held
end

-- With several watchers, the one seeing it longest decides: every later one saw it there too.
function Rules.Earliest (sinces)
	local earliest
	for _, since in ipairs (sinces) do
		if not earliest or since < earliest then earliest = since end
	end
	return earliest
end
```

If the doll has moved more than `REWIND_TOLERANCE` since then, it is put back where it was
(the server's own recorded position, not one anybody sent). If not, it just stops. With
several watchers, the one who has been seeing it longest decides, so that everyone agrees:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:Rewind ()
	local doll = self.state.doll
	local sinces = {}
	for _, since in pairs (doll.watchers) do sinces [#sinces + 1] = since end
	local earliest = Rules.Earliest (sinces)
	if not earliest then return end
	local held = Rules.Rewind (doll.history, earliest, self:GetPos (), Rules.REWIND_TOLERANCE)
	if held then
		self:SetPos (Vector (held.x, held.y, held.z))
		self:Repath ()
	end
	self:Halt ()
end
```

The phase rules run after that, on the position the doll was put back to. So "noticed inside
the last 100 units" is judged by where the doll was on that player's screen, not by where
the server had moved it in the meantime.

### 4. A claim is checked, and the server keeps its own test

A client's "I see it" is a claim. Before acting on it the server asks whether its own view
test could support it: was the doll, anywhere along its track over the time the claim
covers, inside that player's view cone widened by `CLAIM_MARGIN` degrees, with a clear line
from the player's eyes to it? If not, the claim is ignored and counted. A player facing the
doll through a wall supports no claim. Reports are also limited, to `REPORTS_A_SECOND` from
each player: more than an honest client sends, because a network can deliver several at once.

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:HearReport (ply, seeing, now)
	local doll = self.state.doll
	doll.reports [ply] = doll.reports [ply] or Rules.NewReportCount (now)
	if not doll.reports [ply]:Admit (now) then return end
	if not seeing or not ply:Alive () then
		doll.watchers [ply] = nil
		return
	end
	local since = Rules.SeenSince (now, ply:Ping () / 1000, Rules.DRAW_DELAY)
	local positions = doll.history:Between (since, now)
	local centre = self:OBBCenter ()
	for i, position in ipairs (positions) do
		positions [i] = { x = position.x + centre.x, y = position.y + centre.y, z = position.z + centre.z }
	end
	local eye, forward, half = ply:EyePos (), ply:GetAimVector (), ViewHalfAngle (ply)
	local function Clear (position)
		return self:ClearLine (eye, Vector (position.x, position.y, position.z), ply)
	end
	if not Rules.ClaimHolds (eye, forward, half, Rules.CLAIM_MARGIN, positions, Clear) then
		doll.refused = doll.refused + 1
		return
	end
	-- said again, it still began when it first did
	doll.watchers [ply] = Rules.Earliest ({ since, doll.watchers [ply] })
	self:Rewind ()
end
```

And the server's own test needs no client at all. Every update, a player the server itself
finds looking freezes the doll, whatever that player's client says or fails to say; a
player's standing claim counts only while the widened server test still supports it:

<!-- reference: quote examples/nextbot2_haunted_doll/lua/entities/npc_haunted_doll/init.lua -->

```lua
function ENT:IsWatched ()
	local watchers = self.state.doll.watchers
	for _, ply in player.Iterator () do
		if ply:Alive () then
			if self:SeenBy (ply, 0) then return true end
			if watchers [ply] then
				if self:SeenBy (ply, Rules.CLAIM_MARGIN) then return true end
				watchers [ply] = nil
			end
		end
	end
	return false
end
```

What a dishonest client can and cannot do:

- A client that **never reports** gains nothing for anyone else: the server's own test
  still freezes the doll for it. It only loses the early freeze on its own screen.
- A client that **claims to see it when it does not** is refused unless the server's
  widened test agrees: the doll was near its view, with nothing between them. The most it
  can do then is freeze the doll, and move it back by at most a second along the track it
  really walked.
- No client can put the doll anywhere the server did not already have it.

### 5. Teleports

A teleport is the one change of place that is not movement along a path. The doll teleports
only when the rules allow it: when nobody watches it (by the server's test and the
standing claims together), or when it has been watched for its whole cooldown. That second
case is the single allowed visible change: **it vanishes in plain view**, and the server
tells the clients so (`VanishedKey`). Nothing in this
example tries to time the vanishing for a moment the watcher's view is broken.

When the doll teleports, the server starts a fresh history, so that no "where was it"
lookup ever lands between the old place and the new.

### Choosing the tolerances

| Constant | What it trades | How to choose it |
|---|---|---|
| `REWIND_TOLERANCE` (16 units) | Below it the doll just stops; above it the doll is put back | Small enough that stopping short of a rewind makes no difference to the rules. The engine moves a NextBot in steps (`nb_update_frequency`, 0.1 s by default), about 42 units each at 420 units a second, so a rewind lands within a step of what the watcher saw; the watcher, whose drawing is frozen, does not see the difference |
| `DRAW_DELAY` (0.15 s) | How far behind what it last heard a client is assumed to draw the doll | `DELAY` in `base_nextbot2/body/cl_smooth.lua`. A client with `nextbot2_smooth 0` draws by the engine's interpolation instead (`cl_interp`, 0.1 s by default) |
| `HISTORY_SPAN` (1 s) | The oldest moment the doll can be put back to | At least the worst latency you want to cover plus `DRAW_DELAY`. A player with more latency than this is treated as having this much |
| `CLAIM_MARGIN` (15 degrees) | How far past the server's cone a client's claim is still believed | How far a head can turn in the latency you cover. It also bounds what a lying client can do |
| `VIEW_MARGIN` (8 degrees) | How early, before the screen's edge, the doll stops | Larger is safer and makes the doll more timid |

The quantity to keep in mind is **latency × burst speed**: at 420 units a second, 100 ms of
latency plus 150 ms of drawing delay is 105 units of movement the server made that the
watcher must never see. That is twice the critical step, which is why the rewind exists:
without it a doll could cross from 100 to 50 units inside the delay.

### What this does not cover

- The doll is drawn frozen only while the entity is known to the client. If the server
  moves it out of the client's potentially visible set while the client still shows it
  frozen, the engine stops drawing it and it disappears in view.
- The cone is an approximation of the screen, chosen to be too wide rather than too
  narrow. Mirrors, cameras and render targets are not considered: only the main view.
- `Player:Ping ()` is an average. A sudden spike in latency is not reflected at once.
- Spectators and players watching through another player's eyes are tested by their own
  eye position on the server, which may not match what they see.

## Trying it

1. Copy `examples/nextbot2_haunted_doll/` into `garrysmod/addons/`.
2. Load a map with a nav mesh, on a server with `gmsv_nextbot2`.
3. Spawn "Haunted Doll" from the spawn menu's NPC tab under "NextBot2 examples", or run
   `ent_create npc_haunted_doll`.
4. Watch its actions with `nb2_debug_select` and `nb2_debug BEHAVIOR`
   ([console commands](../nextbot2/console.md)).

## What a live check must cover

Nothing below has been done yet.

- The entity spawns, with its vision cut, without errors; the model stands on the ground
  with the hull given.
- Stalking: it lands in the band, out of sight; a sound from `ambient/chatter/` plays and
  fades when looked at; watched, it holds and vanishes after the cooldown; looked away
  from, it relocates; unnoticed for 8 seconds, it approaches.
- Approaching: it moves at speed while unseen, stops dead when looked at (no slide), and
  the footstep sound plays every few seconds only while it moves.
- The critical step: looked at inside 100 units, it retreats; reaching 50 unnoticed, it
  strikes for half the player's current health with both sounds.
- Retreating: it leaves unseen when possible, rests, and stalks again.
- Latency: with `net_fakelag` at several values and two clients, no client ever sees the
  doll change position while it is on screen, including at the screen's edges and
  corners; the rewind puts it back where the watcher saw it, within a step; two watchers agree.
- Look away from an approaching doll and back to where it was: it is drawn where it is now,
  never at the place it left.
- Watched for its whole cooldown, it disappears from the watcher's screen at once, also when
  its new place is close enough for the client still to be sent it.
- A player facing the doll through a wall neither freezes it nor puts it back.
- A client that sends no reports, and one that sends false ones, change nothing for other
  players.
- `nav` maps without hiding spots, maps with no nav mesh, a server with no players, and a
  player dying or disconnecting mid-phase.
