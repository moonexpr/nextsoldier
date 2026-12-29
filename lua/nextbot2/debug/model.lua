-- The NextBot debug layer's rules (nextbot2.debug, nextsoldier_nb_*), after
-- Sandcastle's wetsands (features/nbdebug/model.lua): the
-- engine's nb_select, nb_debug and nb_debug_filter, redone for what the
-- engine cannot see: our Lua Behaviors, the costs our path strategies give
-- (nextsoldier.locomotion's path strategies), and the routes foundation.graph.pathfinder searches.
--
-- Layers: PATH (the computed path by move type, its cost and timing), COST
-- (every area the search considered, by cost so far), BEHAVIOR (the action
-- stack and its recent changes), LOOK_AT (its attention's focus: what its head
-- turns to, and whether it snaps there), VISION (its field of view, what near it
-- is in sight, its enemy and where it believes the enemy is), NAV (nav areas near the NPC), NOTES (the
-- live nav annotations near it and what they brief it), the custom slots GAME1 (the gamemode's)
-- and ADDON1 to ADDON3 (the addons'), each drawing what the library that claimed it draws, and
-- MARKS (each time the system stepped in on the NPC's movement: recovered, hopped, sent
-- aside..., marked where it happened). A superadmin's
-- Subscription holds the layers, a filter and a selection; the controller
-- watches an NPC only while some subscription wants it (PathWatch,
-- WatchesBehavior), so nothing is recorded for NPCs nobody is looking at.
local error, format, ipairs, pairs, setmetatable, tonumber, tostring, type =
error, string.format, ipairs, pairs, setmetatable, tonumber, tostring, type
local cos, floor, huge, pi, sin, sqrt = math.cos, math.floor, math.huge, math.pi, math.sin, math.sqrt
local concat, sort = table.concat, table.sort
local find, lower, rep, sub, upper = string.find, string.lower, string.rep, string.sub, string.upper
local Npc = generator.state_chart
local Sets = world.sets
local Ring = list.ring
module ("nextbot2.debug.model")

-------------------------------------------------------------------------------
-- Layers (nb_debug)

--- The layer showing the selected actor's computed path by move type, its cost and the time its search
--- took.
PATH = "PATH"
--- The layer showing every area the selected actor's search considered, coloured by its cost so far.
COST = "COST"
--- The layer showing the selected actor's action stack and its recent changes.
BEHAVIOR = "BEHAVIOR"
--- The layer showing the focus of the selected actor's attention: what its head turns to, and whether
--- it snaps there.
LOOK_AT = "LOOK_AT"
--- The layer showing the selected actor's field of view, what near it is in sight, its enemy and where
--- it believes the enemy is.
VISION = "VISION"
--- The layer showing the nav areas near the selected actor.
NAV = "NAV"
--- The layer marking each time the system stepped in on the selected actor's movement, where it
--- happened (`MARK_KINDS`).
MARKS = "MARKS"
--- The layer showing the live nav annotations near the selected actor, and what they brief it.
NOTES = "NOTES"
--- The gamemode's custom slot: a layer that draws nothing until the gamemode claims it with `Claim`.
GAME1 = "GAME1"
--- The first of the addons' custom slots: a layer that draws nothing until an addon claims it with
--- `Claim`.
ADDON1 = "ADDON1"
--- The second of the addons' custom slots, claimed as `ADDON1` is.
ADDON2 = "ADDON2"
--- The third of the addons' custom slots, claimed as `ADDON1` is.
ADDON3 = "ADDON3"
--- The custom slots, in order.
---@type table
SLOTS = { GAME1, ADDON1, ADDON2, ADDON3 }
--- Each custom slot's kind: `"game"` for the gamemode's, `"addon"` for an addon's.
---@type table
SLOT_KINDS =
{
	[GAME1] = "game",
	[ADDON1] = "addon",
	[ADDON2] = "addon",
	[ADDON3] = "addon"
}
--- The layers, in order. `NOTES` follows `NAV`, so the prefix `N` still names `NAV`.
---@type table
LAYERS = { PATH, COST, BEHAVIOR, LOOK_AT, VISION, NAV, NOTES, GAME1, ADDON1, ADDON2, ADDON3, MARKS }
local LAYER = Sets.Named ("nb2_debug layer", LAYERS)

--- The token of `nb2_debug` that turns every layer on.
ALL_TOKEN = "ALL"
--- The engine's `nb_debug` shorthand for `ALL_TOKEN`, which `nb2_debug` takes too.
ALL_SHORTHAND = "*"
--- The token of `nb2_debug` that turns every layer off.
OFF_TOKEN = "OFF"
--- The token that asks nb2_debug for its help, the claimed slots and their labels among it.
HELP_TOKEN = "HELP"

local function Copy (set)
	local copy = {}
	for k, v in pairs (set) do copy [k] = v end
	return copy
end

-- nb_debug's match: the token is a prefix of the name, in any case.
local function IsPrefix (token, name)
	return #token > 0 and upper (sub (name, 1, #token)) == upper (token)
end

local function LayerOf (token)
	return LAYER:Match (token)
end

--- The layers after an `nb2_debug` command. No token turns every layer off; `ALL` (or `*`) turns
--- every one on and `OFF` every one off; `HELP`, the whole word, asks for the help and toggles
--- nothing; any other token, but the empty one, toggles the first layer in `LAYERS`' order whose
--- name begins with it, in any case, so `N` toggles `NAV` and never `NOTES`. The empty token names no
--- layer.
---@param current table The layers on now, layer -> true, which is left alone.
---@param tokens table The command's arguments, a list of strings.
---@return table layers The new set, layer -> true.
---@return table unknown The tokens that named no layer, in order.
---@return boolean help True where `HELP` was among the tokens.
function ParseLayers (current, tokens)
	if #tokens == 0 then return {}, {}, false end
	local layers, unknown, help = Copy (current), {}, false
	for _, token in ipairs (tokens) do
		local layer = LayerOf (token)
		if upper (token) == HELP_TOKEN then
			help = true
		elseif token == ALL_SHORTHAND or upper (token) == ALL_TOKEN then
			layers = {}
			for _, each in ipairs (LAYERS) do layers [each] = true end
		elseif upper (token) == OFF_TOKEN then
			layers = {}
		elseif layer then
			layers [layer] = not layers [layer] or nil
		else
			unknown [#unknown + 1] = token
		end
	end
	return layers, unknown, help
end

--- The layers that are on, in `LAYERS`' order.
---@param layers table A set of layers, layer -> true.
---@return table names A new list of the layers' names.
function LayerNames (layers)
	local names = {}
	for _, layer in ipairs (LAYERS) do
		if layers [layer] then names [#names + 1] = layer end
	end
	return names
end

--- The layers that are on, as text: their names in `LAYERS`' order with a space between, or
--- `"off"` where none is.
---@param layers table A set of layers, layer -> true.
---@return string text
function DescribeLayers (layers)
	local names = LayerNames (layers)
	if #names == 0 then return "off" end
	return concat (names, " ")
end

-------------------------------------------------------------------------------
-- The custom slots: a library claims one, with a drawer and a label for `nb2_debug HELP`

-- A kind of slot, as FirstVacant takes it.
local SLOT_KIND = Sets.Named ("nb2_debug slot kind", { "game", "addon" })

-- An unknown slot is the caller's mistake, blamed on whoever called the function at level.
local function KnownSlot (slot, level)
	if SLOT_KINDS [slot] == nil then error (format ("nb2_debug: no custom slot %s", tostring (slot)), level + 1) end
end

local function Refuse (slot, holder, level)
	error (format ("nb2_debug: the slot %s is held by %s", slot, holder), level + 1)
end

--- A set of custom slots and their claims. The layer's own functions (`Claim`, `IsVacant`,
--- `FirstVacant`, `Release`, `Claims`, `Help`) are one set's; a test makes its own with `NewSlots`.
---@class nextbot2.debug.model.Slots
---@type nextbot2.debug.model.Slots
Slots = {}
Slots.__index = Slots

--- Makes a set of custom slots, every one vacant.
---@return nextbot2.debug.model.Slots slots
function NewSlots ()
	return setmetatable ({ held = {} }, Slots)
end

local function ClaimSlot (self, slot, holder, label, draw, level)
	KnownSlot (slot, level + 1)
	if type (holder) ~= "string" then error ("nb2_debug: a claim names its holder", level + 1) end
	if type (label) ~= "string" then error ("nb2_debug: a claim has a label for the command's help", level + 1) end
	if type (draw) ~= "function" then error ("nb2_debug: a claim has a drawer", level + 1) end
	local held = self.held [slot]
	if held and held.holder ~= holder then Refuse (slot, held.holder, level + 1) end
	self.held [slot] =
	{
		slot = slot,
		holder = holder,
		label = label,
		draw = draw
	}
end

local function IsSlotVacant (self, slot, level)
	KnownSlot (slot, level + 1)
	local held = self.held [slot]
	if held then return false, held.holder end
	return true
end

local function FirstVacantSlot (self, kind, holder)
	SLOT_KIND:Check (kind)
	for _, slot in ipairs (SLOTS) do
		local held = self.held [slot]
		if SLOT_KINDS [slot] == kind and held and held.holder == holder then return slot end
	end
	for _, slot in ipairs (SLOTS) do
		if SLOT_KINDS [slot] == kind and self.held [slot] == nil then return slot end
	end
	return nil
end

local function ReleaseSlot (self, slot, holder, level)
	KnownSlot (slot, level + 1)
	local held = self.held [slot]
	if held and held.holder ~= holder then Refuse (slot, held.holder, level + 1) end
	self.held [slot] = nil
end

local function SlotClaims (self)
	local claims = {}
	for _, slot in ipairs (SLOTS) do
		local held = self.held [slot]
		if held then
			claims [#claims + 1] =
			{
				slot = held.slot,
				holder = held.holder,
				label = held.label,
				draw = held.draw
			}
		end
	end
	return claims
end

local LAYERS_HELP = "Toggle bot debug layers: " .. concat (LAYERS, " ") .. ", ALL or OFF"

local function SlotsHelp (self)
	local parts = { LAYERS_HELP }
	for _, claim in ipairs (SlotClaims (self)) do parts [#parts + 1] = claim.slot .. ": " .. claim.label end
	return concat (parts, "; ")
end

--- Claims a slot for a holder, which draws it from then on: on a client the drawer is called
--- each frame the viewer shows the slot, in the world pass; on the server it is called each
--- tick of the layer with the players who show it, to send them what to draw, and with an empty
--- list while nobody shows it, from the tick it is claimed. The same holder claiming again
--- replaces its own claim, so a live reload is safe.
---@param slot string A custom slot (`SLOTS`); an unknown one is refused.
---@param holder string The library claiming it.
---@param label string What `nb2_debug HELP` shows for it.
---@param draw function Its drawer: `draw ()` on a client, `draw (viewers, now)` on the server.
---@return nil
function Slots:Claim (slot, holder, label, draw)
	ClaimSlot (self, slot, holder, label, draw, 2)
end

--- Whether a slot is free, and who holds it when it is not.
---@param slot string A custom slot; an unknown one is refused.
---@return boolean vacant True while nobody holds it.
---@return string? holder Its holder, while it is held.
function Slots:IsVacant (slot)
	return IsSlotVacant (self, slot, 2)
end

--- The first free slot of a kind, or the one the holder already holds of it.
---@param kind string `"game"` or `"addon"`; another is refused.
---@param holder? string The library asking.
---@return string? slot Nil where every slot of the kind is held by another.
function Slots:FirstVacant (kind, holder)
	return FirstVacantSlot (self, kind, holder)
end

--- Frees a slot its holder holds; another holder's release is refused, naming the holder.
---@param slot string A custom slot; an unknown one is refused.
---@param holder string The library releasing it.
---@return nil
function Slots:Release (slot, holder)
	ReleaseSlot (self, slot, holder, 2)
end

--- The claims, in `SLOTS`' order, each `{ slot, holder, label, draw }`.
---@return table claims A new list.
function Slots:Claims ()
	return SlotClaims (self)
end

--- What `nb2_debug HELP` prints: every layer, then each claimed slot with its label.
---@return string help
function Slots:Help ()
	return SlotsHelp (self)
end

--- The layer's own set of slots, which the libraries above it claim from. A live reload of this file
--- keeps the set and gives it the new methods, so every claim on it stays.
---@type nextbot2.debug.model.Slots
Shared = Shared or NewSlots ()
setmetatable (Shared, Slots)

--- Claims one of the layer's slots (`Slots:Claim`).
---@param slot string A custom slot; an unknown one is refused.
---@param holder string The library claiming it.
---@param label string What `nb2_debug HELP` shows for it.
---@param draw function Its drawer: `draw ()` on a client, `draw (viewers, now)` on the server.
---@return nil
function Claim (slot, holder, label, draw)
	ClaimSlot (Shared, slot, holder, label, draw, 2)
end

--- Whether one of the layer's slots is free, and who holds it when it is not.
---@param slot string A custom slot; an unknown one is refused.
---@return boolean vacant True while nobody holds it.
---@return string? holder Its holder, while it is held.
function IsVacant (slot)
	return IsSlotVacant (Shared, slot, 2)
end

--- The layer's first free slot of a kind, or the one the holder already holds of it.
---@param kind string `"game"` or `"addon"`; another is refused.
---@param holder? string The library asking.
---@return string? slot Nil where every slot of the kind is held by another.
function FirstVacant (kind, holder)
	return FirstVacantSlot (Shared, kind, holder)
end

--- Frees one of the layer's slots; another holder's release is refused, naming the holder.
---@param slot string A custom slot; an unknown one is refused.
---@param holder string The library releasing it.
---@return nil
function Release (slot, holder)
	ReleaseSlot (Shared, slot, holder, 2)
end

--- The layer's claims, in `SLOTS`' order, each `{ slot, holder, label, draw }`.
---@return table claims A new list.
function Claims ()
	return SlotClaims (Shared)
end

--- What `nb2_debug HELP` prints: the layers, and each of the layer's claimed slots with its label.
---@return string help
function Help ()
	return SlotsHelp (Shared)
end

--- The help the engine shows for `nb2_debug`. The engine keeps a command's help from its first
--- registration, so this one names no claim and points to `nb2_debug HELP` for them.
---@return string help
function CommandHelp ()
	return LAYERS_HELP .. "; HELP lists the custom slots claimed, each with its label"
end

-------------------------------------------------------------------------------
-- The filter (nb_debug_filter). An actor, as the filter and the subscriptions
-- see an NPC: { key (the controller's handle), index (entity index), class,
-- variant (its model's module name) }.

--- Makes an empty filter, which passes every actor.
---@return table filter `{ indexes, names }`, both empty lists.
function NewFilter ()
	return
	{
		indexes = {},
		names = {}
	}
end

--- The filter after an `nb2_debug_filter` command. No token clears it; otherwise each token is
--- added to it, a positive whole number as an entity index and anything else as a name, in lower
--- case.
---@param current table The filter now, which is left alone.
---@param tokens table The command's arguments, a list of strings.
---@return table filter A new filter.
function ParseFilter (current, tokens)
	if #tokens == 0 then return NewFilter () end
	local filter =
	{
		indexes = Copy (current.indexes),
		names = Copy (current.names)
	}
	for _, token in ipairs (tokens) do
		local index = tonumber (token)
		if index and index > 0 and index == floor (index) then
			filter.indexes [#filter.indexes + 1] = index
		else
			filter.names [#filter.names + 1] = lower (token)
		end
	end
	return filter
end

-- A variant's own name: the last part of its module name.
local function ShortName (variant)
	local short = variant
	local dot = find (short, ".", 1, true)
	while dot do
		short = sub (short, dot + 1)
		dot = find (short, ".", 1, true)
	end
	return short
end

local function NameMatches (name, bot)
	return IsPrefix (name, bot.class) or IsPrefix (name, bot.variant) or IsPrefix (name, ShortName (bot.variant))
end

--- Whether an actor passes a filter: its entity index is listed, or a name listed is a prefix of its
--- class, its variant or the last part of its variant. An empty filter passes every actor.
---@param filter table A filter, as `NewFilter` and `ParseFilter` make one.
---@param bot table The actor as the layer sees it: `{ key, index, class, variant }`.
---@return boolean passes
-- NextBotManager::IsDebugFilterMatch.
function FilterMatches (filter, bot)
	if #filter.indexes == 0 and #filter.names == 0 then return true end
	for _, index in ipairs (filter.indexes) do
		if index == bot.index then return true end
	end
	for _, name in ipairs (filter.names) do
		if NameMatches (name, bot) then return true end
	end
	return false
end

--- A filter as text: its indexes as `#12`, then its names, or `"none (every NPC)"` where it is
--- empty.
---@param filter table A filter.
---@return string text
function DescribeFilter (filter)
	local parts = {}
	for _, index in ipairs (filter.indexes) do parts [#parts + 1] = "#" .. index end
	for _, name in ipairs (filter.names) do parts [#parts + 1] = name end
	if #parts == 0 then return "none (every NPC)" end
	return concat (parts, " ")
end

-------------------------------------------------------------------------------
-- Selection (nb_select)

--- The entity index a command's first token names, as the context menu's commands name their actor.
--- `0` is `NO_SELECTION`, no actor.
---@param tokens table The command's arguments, a list of strings.
---@return number? index Nil without a token, or for a token that is no index.
---@return string? token The token, where it is no index.
function ParseIndex (tokens)
	local token = tokens [1]
	if token == nil then return nil end
	local index = tonumber (token)
	if index == nil or index < 0 or index ~= floor (index) then return nil, token end
	return index
end

--- The actor with an entity index.
---@param bots table The actors as the layer sees them, each `{ key, index, class, variant }`.
---@param index number An entity index.
---@return table? bot Nil where none has it.
function BotAt (bots, index)
	for _, bot in pairs (bots) do
		if bot.index == index then return bot end
	end
	return nil
end

--- The actor with a name, in any case.
---@param bots table The actors as the layer sees them, each `{ key, index, class, variant, name? }`.
---@param name string A bot player's name.
---@return table? bot Nil where none has it; of several with it, the one of the lowest entity index.
function BotNamed (bots, name)
	local wanted, found = string.lower (name), nil
	for _, bot in pairs (bots) do
		if bot.name and string.lower (bot.name) == wanted and (found == nil or bot.index < found.index) then found = bot end
	end
	return found
end

--- How near the crosshair an actor is picked: the cosine of the angle between the aim and the actor,
--- as the engine's `nb_select` picks one.
-- CC_SelectBot's Selector.
SELECT_MIN_DOT = 0.98

--- The nearest live candidate within the crosshair's cone, whose cosine is `SELECT_MIN_DOT`.
---@param eye table Where the player looks from, a `{ x, y, z }` point or a `Vector`.
---@param forward table The way the player aims, a unit vector.
---@param candidates table A list, each `{ center, alive, ... }`, `center` a point.
---@return table? candidate Nil where none is alive within the cone.
function Pick (eye, forward, candidates)
	local pick, pickRange = nil, huge
	for _, candidate in ipairs (candidates) do
		if candidate.alive then
			local c = candidate.center
			local dx, dy, dz = c.x - eye.x, c.y - eye.y, c.z - eye.z
			local range = sqrt (dx * dx + dy * dy + dz * dz)
			local dot = range > 0 and (dx * forward.x + dy * forward.y + dz * forward.z) / range or 0
			if dot > SELECT_MIN_DOT and range < pickRange then
				pick, pickRange = candidate, range
			end
		end
	end
	return pick
end

-------------------------------------------------------------------------------
-- Subscriptions: one per superadmin

--- A superadmin's subscription to the layer: the layers they show, their filter and the actor they
--- selected. The server keeps one for each superadmin, and draws for each what it wants.
---@class nextbot2.debug.model.Subscription
---@type nextbot2.debug.model.Subscription
Subscription = {}
Subscription.__index = Subscription

--- Makes a subscription with no layer on, an empty filter and no actor selected.
---@return nextbot2.debug.model.Subscription subscription
function NewSubscription ()
	return setmetatable (
		{
			layers = {},
			filter = NewFilter (),
			selected = nil -- an actor's key
		}, Subscription)
end

--- Sets its layers by an `nb2_debug` command, as `ParseLayers` reads one.
---@param tokens table The command's arguments, a list of strings.
---@return table unknown The tokens that named no layer.
---@return boolean help True where `HELP` was among the tokens.
function Subscription:SetLayers (tokens)
	local layers, unknown, help = ParseLayers (self.layers, tokens)
	self.layers = layers
	return unknown, help
end

--- Sets its filter by an `nb2_debug_filter` command, as `ParseFilter` reads one.
---@param tokens table The command's arguments, a list of strings.
---@return nil
function Subscription:SetFilter (tokens)
	self.filter = ParseFilter (self.filter, tokens)
end

--- Selects an actor, or clears the selection.
---@param key any? The actor's key, its controller's handle, or nil to clear it.
---@return nil
function Subscription:Select (key)
	self.selected = key
end

--- Forgets an actor that was removed: the selection is cleared where it was that actor.
---@param key any The actor's key.
---@return nil
function Subscription:Forget (key)
	if self.selected == key then self.selected = nil end
end

--- Whether a layer is on.
---@param layer string A layer, one of `LAYERS`.
---@return boolean shows
function Subscription:Shows (layer)
	return self.layers [layer] == true
end

--- Whether it wants anything drawn: an actor selected, or a layer on.
---@return boolean active
function Subscription:IsActive ()
	return self.selected ~= nil or #LayerNames (self.layers) > 0
end

--- Whether it draws an actor: with a selection, the selected actor alone, whatever the filter; without
--- one, every actor the filter passes.
---@param bot table The actor as the layer sees it: `{ key, index, class, variant }`.
---@return boolean draws
function Subscription:Draws (bot)
	if self.selected ~= nil then return bot.key == self.selected end
	return FilterMatches (self.filter, bot)
end

-- The layers drawn for the selected NPC alone.
local SELECTED_ONLY =
{
	[COST] = true,
	[NAV] = true,
	[NOTES] = true,
	[MARKS] = true
}

-------------------------------------------------------------------------------
-- Marks (MARKS): the system stepping in on an NPC's movement, each told as
-- it happens (the hook WSNpcMark) with what happened (detail), where it was
-- (from) and, when moved, where it was put (to).

--- A mark's kind: the actor was put back where it can walk, stranded or off the mesh.
MARK_RECOVERED = "recovered"
--- A mark's kind: the actor was carried over what stopped it, toward its waypoint.
MARK_HOP = "hop"
--- A mark's kind: the actor was stuck, and stepped aside onto a new route.
MARK_SIDESTEP = "sidestep"
--- A mark's kind: the actor was stuck, and its path was planned again from where it stands.
MARK_REPATH = "repath"
--- A mark's kind: the actor was let through something only NPCs collide with.
MARK_PASS = "pass"
--- A mark's kind: the actor was sent round a solid entity, a cart or a prop.
MARK_DETOUR = "detour"
--- A mark's kind: the actor was stuck past every remedy, and its trip ended.
MARK_GAVE_UP = "gave_up"
--- A mark's kind: the actor was held up by a door for too long.
MARK_DOOR = "door"
--- A mark's kind: the actor was pulled out of a cart that drove over it.
MARK_CART = "cart"
--- The kinds of mark, in the order above. Another kind is refused.
---@type table
MARK_KINDS = { MARK_RECOVERED, MARK_HOP, MARK_SIDESTEP, MARK_REPATH, MARK_PASS, MARK_DETOUR, MARK_GAVE_UP, MARK_DOOR, MARK_CART }
local MARK_KIND = Sets.Named ("NPC mark", MARK_KINDS)

local MARK_LABELS =
{
	[MARK_RECOVERED] = "RECOVERED",
	[MARK_HOP] = "HOPPED",
	[MARK_SIDESTEP] = "STUCK: STEPPED ASIDE",
	[MARK_REPATH] = "STUCK: NEW PATH",
	[MARK_PASS] = "LET THROUGH",
	[MARK_DETOUR] = "DETOUR",
	[MARK_GAVE_UP] = "STUCK: GAVE UP",
	[MARK_DOOR] = "DOOR",
	[MARK_CART] = "PULLED OUT OF CART"
}

--- How long a mark stays drawn, in seconds, fading out.
MARK_SECONDS = 15

--- A mark kind's label, as the layer prints it: `"RECOVERED"`, `"STUCK: NEW PATH"`. A kind not in
--- `MARK_KINDS` is refused.
---@param kind string A mark's kind.
---@return string label
function MarkLabel (kind)
	return MARK_LABELS [MARK_KIND:Check (kind)]
end

--- A mark's line, its actor's index, its kind's label and its detail: `"#195 RECOVERED: stranded"`.
---@param mark table `{ index, kind, detail }`, `detail` a string, empty for none.
---@return string line
function MarkLine (mark)
	local line = "#" .. mark.index .. " " .. MarkLabel (mark.kind)
	if mark.detail ~= "" then line = line .. ": " .. mark.detail end
	return line
end

--- How opaque a mark is drawn, from `1` when new down toward `0` at `MARK_SECONDS`.
---@param age number How long ago it was made, in seconds.
---@return number? alpha Nil once it is gone.
function MarkAlpha (age)
	if age >= MARK_SECONDS then return nil end
	return 1 - age / MARK_SECONDS
end

--- Whether it wants a layer drawn for an actor. A layer that draws the selected actor alone (`COST`,
--- `NAV`, `NOTES` and `MARKS`) is wanted only for the actor selected.
---@param bot table The actor as the layer sees it: `{ key, index, class, variant }`.
---@param layer string A layer, one of `LAYERS`.
---@return boolean wants
function Subscription:Wants (bot, layer)
	if not self:Shows (layer) then return false end
	if SELECTED_ONLY [layer] then return bot.key == self.selected end
	return self:Draws (bot)
end

--- What to record of an actor's path searches. Its costs, the areas explored for `COST` and
--- `nb2_dump`, are recorded while some subscription has it selected.
---@param subscriptions table The superadmins' subscriptions, a list.
---@param bot table The actor as the layer sees it: `{ key, index, class, variant }`.
---@return table? watch `{ costs }`, or nil where no subscription draws its `PATH` or has it
--- selected.
function PathWatch (subscriptions, bot)
	local watched, costs = false, false
	for _, sub in ipairs (subscriptions) do
		if sub.selected == bot.key then
			watched, costs = true, true
		elseif sub:Wants (bot, PATH) then
			watched = true
		end
	end
	if not watched then return nil end
	return { costs = costs }
end

--- Whether some subscription wants the actor's `LOOK_AT` layer drawn.
---@param subscriptions table The superadmins' subscriptions, a list.
---@param bot table The actor as the layer sees it.
---@return boolean watched
function WatchesLookAt (subscriptions, bot)
	for _, sub in ipairs (subscriptions) do
		if sub:Wants (bot, LOOK_AT) then return true end
	end
	return false
end

--- Whether some subscription wants the actor's `VISION` layer drawn.
---@param subscriptions table The superadmins' subscriptions, a list.
---@param bot table The actor as the layer sees it.
---@return boolean watched
function WatchesVision (subscriptions, bot)
	for _, sub in ipairs (subscriptions) do
		if sub:Wants (bot, VISION) then return true end
	end
	return false
end

--- Whether some subscription wants the actor's `BEHAVIOR` layer drawn, so its changes are logged.
---@param subscriptions table The superadmins' subscriptions, a list.
---@param bot table The actor as the layer sees it.
---@return boolean watched
function WatchesBehavior (subscriptions, bot)
	for _, sub in ipairs (subscriptions) do
		if sub:Wants (bot, BEHAVIOR) then return true end
	end
	return false
end

-------------------------------------------------------------------------------
-- VISION: what an actor's sight is drawn by. Its field of view and what it notices
-- wherever it stands are the native vision's defaults (native/src/nextbot/
-- vision.rs: FIELD_OF_VIEW, NOTICE_NEAR), unless its class sets its own (Vision); its range
-- (SIGHT_RANGE, 15000) is too far to draw, so the cone is CONE_LENGTH long and
-- the bodies drawn are those within SIGHTINGS_RADIUS of it.

--- The native vision's field of view, in degrees, the whole cone: what an actor's cone is drawn with
--- where its class sets none.
FIELD_OF_VIEW = 150
--- The native vision's notice range, in units, within which an actor notices a body wherever it
--- faces: what is drawn where its class sets none.
NOTICE_NEAR = 200
--- How long the field-of-view cone is drawn, in units. An actor's sight range is too far to draw.
CONE_LENGTH = 400
--- How far from an actor the bodies in its sight are drawn, in units.
SIGHTINGS_RADIUS = 1500

--- An actor's field of view and notice range, which its cone is drawn with: those its class sets,
--- where it sets them, else the native vision's `FIELD_OF_VIEW` and `NOTICE_NEAR`.
---@param overrides table? What its subject's `GetVisionParameters ()` answers: its class's
--- `fieldOfView` and `noticeNear` among the keys its vision is made with; nil for none.
---@return number fieldOfView In degrees, the whole cone.
---@return number noticeNear In units.
function GetVisionCone (overrides)
	overrides = overrides or {}
	local fov, notice = overrides.fieldOfView, overrides.noticeNear
	if fov == nil then fov = FIELD_OF_VIEW end
	if notice == nil then notice = NOTICE_NEAR end
	return fov, notice
end

--- The ends of a field of view's two edges, level with the eyes.
---@param eyes table Where the actor sees from, a `{ x, y, z }` point.
---@param yaw number The way it faces, in degrees.
---@param fov number Its field of view, in degrees, the whole cone.
---@param length number How long each edge is drawn.
---@return table left The end of the edge to its left, a point.
---@return table right The end of the edge to its right, a point.
function ConeEdges (eyes, yaw, fov, length)
	local function Edge (degrees)
		local radians = (yaw + degrees) * pi / 180
		return { x = eyes.x + cos (radians) * length, y = eyes.y + sin (radians) * length, z = eyes.z }
	end
	return Edge (fov / 2), Edge (-fov / 2)
end

-------------------------------------------------------------------------------
-- COST: the cost recorder wraps a search's cost function while the NPC is
-- selected. A negative cost is impassable (Path.IMPASSABLE, IPathCost).

--- What records a path search's costs while its actor is selected: each call of the search's cost
--- function, kept as each area's cheapest cost so far. A negative cost is impassable.
---@class nextbot2.debug.model.CostRecorder
---@type nextbot2.debug.model.CostRecorder
CostRecorder = {}
CostRecorder.__index = CostRecorder

--- Makes a cost recorder with nothing recorded. It is what a host's `PathDebug ()` answers
--- `NewCostRecorder ()` with, where the host shows NextBot2's own layer.
---@return nextbot2.debug.model.CostRecorder recorder
function NewCostRecorder ()
	return setmetatable (
		{
			areas = {}, -- id -> { id, cost, impassable }
			order = {},
			expandedFrom = {},
			expanded = 0
		}, CostRecorder)
end

--- Records one call of the cost function: the move into an area from another cost `cost`. An area
--- keeps its cheapest cost so far, and is impassable only where every move into it was.
---@param areaId number The area moved into.
---@param fromId number? The area moved from, nil for the start.
---@param cost number The cost so far; negative where the move is impassable.
---@return nil
function CostRecorder:Record (areaId, fromId, cost)
	if fromId ~= nil and not self.expandedFrom [fromId] then
		self.expandedFrom [fromId] = true
		self.expanded = self.expanded + 1
	end
	local area = self.areas [areaId]
	if area == nil then
		area =
		{
			id = areaId,
			cost = cost,
			impassable = cost < 0
		}
		self.areas [areaId] = area
		self.order [#self.order + 1] = area
	elseif cost >= 0 and (area.impassable or cost < area.cost) then
		area.cost, area.impassable = cost, false
	end
end

--- How many areas the search expanded, those it moved out of.
---@return number expanded
function CostRecorder:Expanded ()
	return self.expanded
end

local function CheaperFirst (a, b)
	if a.impassable ~= b.impassable then return b.impassable end
	if a.cost ~= b.cost then return a.cost < b.cost end
	return a.id < b.id
end

--- The areas the search considered, cheapest first and the impassable last.
---@return table explored A new list, each `{ id, cost, impassable }`.
function CostRecorder:Explored ()
	local explored = {}
	for i, area in ipairs (self.order) do
		explored [i] =
		{
			id = area.id,
			cost = area.cost,
			impassable = area.impassable
		}
	end
	sort (explored, CheaperFirst)
	return explored
end

-- The field widths of the nbdebug feature's game events
-- (features/nbdebug/sh.lua), and the most a list of each width holds.
--- Bits of an entity index on the wire.
INDEX_BITS = 16
--- The index sent where no actor is selected.
NO_SELECTION = 0
--- Bits of a count of layers.
LAYER_COUNT_BITS = 4
--- Bits of a count of path points.
POINT_COUNT_BITS = 12
--- Bits of a move type.
MOVE_BITS = 3
--- Bits of a count of areas.
AREA_COUNT_BITS = 16
--- Bits of the count of areas a search explored in all, before they were cut to `MAX_COST_AREAS`.
TOTAL_BITS = 32
--- Bits of a nav area's id.
AREA_ID_BITS = 32
--- Bits of a count of actors.
NPC_COUNT_BITS = 8
--- Bits of a count of text lines.
LINE_COUNT_BITS = 6
--- Bits of a count of an area's attributes.
ATTRIBUTE_COUNT_BITS = 4
--- Bits of a count of corners, a nav area's four.
CORNER_COUNT_BITS = 3
--- The most path points sent, the most `POINT_COUNT_BITS` counts.
---@type number
MAX_POINTS = 2 ^ POINT_COUNT_BITS - 1
--- The most actors sent, the most `NPC_COUNT_BITS` counts.
---@type number
MAX_NPCS = 2 ^ NPC_COUNT_BITS - 1
--- The most lines sent, the most `LINE_COUNT_BITS` counts.
---@type number
MAX_LINES = 2 ^ LINE_COUNT_BITS - 1

-- A snapshot must fit one net message (64 KB). An area on the wire: its id
-- (4 bytes), cost (4), impassable flag, and four corners as net vectors
-- (about 9 bytes each).
--- The size a snapshot must fit, in bytes: one net message, with room to spare.
NET_BUDGET_BYTES = 48000
--- The size of one area on the wire, in bytes: its id, its cost, its impassable flag and its four
--- corners.
COST_AREA_BYTES = 45
--- The most cost areas a snapshot carries.
---@type number
MAX_COST_AREAS = floor (NET_BUDGET_BYTES / COST_AREA_BYTES)

--- At most `limit` of the explored areas: the path's own areas, then an even spread over the rest,
--- so every part of the cost range stays in view.
---@param explored table The areas explored, cheapest first, as `CostRecorder:Explored` gives them.
---@param keepIds table The ids of the path's own areas, a list.
---@param limit number The most areas kept.
---@return table kept A new list of the areas kept.
---@return number dropped How many were dropped.
function Decimate (explored, keepIds, limit)
	local kept = {}
	if #explored <= limit then
		for i, area in ipairs (explored) do kept [i] = area end
		return kept, 0
	end
	local keep, rest = {}, {}
	for _, id in ipairs (keepIds) do keep [id] = true end
	for _, area in ipairs (explored) do
		if keep [area.id] and #kept < limit then
			kept [#kept + 1] = area
		else
			rest [#rest + 1] = area
		end
	end
	local room = limit - #kept
	for i = 0, room - 1 do kept [#kept + 1] = rest [floor (i * #rest / room) + 1] end
	return kept, #explored - #kept
end

--- The colours of the cost ramp, cheapest to dearest: blue, cyan, green, yellow, each
--- `{ r, g, b }`.
---@type table
COST_RAMP =
{
	{ 40, 90, 255 },
	{ 0, 220, 255 },
	{ 60, 230, 90 },
	{ 255, 230, 40 }
}
--- Red, `{ r, g, b }`, for an impassable area, a colour no cost reaches on the ramp.
---@type table
IMPASSABLE_COLOR = { 255, 0, 0 }

--- The lowest and highest cost of the passable areas.
---@param areas table A list, each `{ cost, impassable }`.
---@return number lo `0` where none is passable.
---@return number hi `0` where none is passable.
function CostRange (areas)
	local lo, hi = huge, -huge
	for _, area in ipairs (areas) do
		if not area.impassable then
			if area.cost < lo then lo = area.cost end
			if area.cost > hi then hi = area.cost end
		end
	end
	if lo > hi then return 0, 0 end
	return lo, hi
end

--- The colour of a cost on `COST_RAMP`, from its first colour at `lo` to its last at `hi`. A cost
--- outside the range takes the colour of its nearer end.
---@param cost number The cost.
---@param lo number The lowest cost, as `CostRange` gives it.
---@param hi number The highest cost.
---@return number r
---@return number g
---@return number b
function CostColor (cost, lo, hi)
	local t = 0
	if hi > lo then t = (cost - lo) / (hi - lo) end
	if t < 0 then t = 0 elseif t > 1 then t = 1 end
	local span = t * (#COST_RAMP - 1)
	local i = floor (span) + 1
	if i >= #COST_RAMP then
		local last = COST_RAMP [#COST_RAMP]
		return last [1], last [2], last [3]
	end
	local a, b, f = COST_RAMP [i], COST_RAMP [i + 1], span - (i - 1)
	return floor (a [1] + (b [1] - a [1]) * f + 0.5), floor (a [2] + (b [2] - a [2]) * f + 0.5), floor (a [3] + (b [3] - a [3]) * f + 0.5)
end

-------------------------------------------------------------------------------
-- PATH: what a search computed, reported by whoever ran it

--- A path report's source where the engine's `Path:Compute` searched, priced by NextBot2's cost
--- function.
SOURCE_ENGINE = "Path:Compute"
--- A path report's source where foundation's `graph.pathfinder` searched, for a body that cannot use
--- the engine's search.
SOURCE_ROUTE = "foundation.graph.pathfinder"

--- A path segment's type, as GMod's path segments carry it and the engine's `Path::SegmentType`
--- numbers it.
SEGMENT_ON_GROUND, SEGMENT_DROP_DOWN, SEGMENT_CLIMB_UP, SEGMENT_JUMP_OVER_GAP, SEGMENT_LADDER_UP, SEGMENT_LADDER_DOWN = 0, 1, 2, 3, 4, 5

--- A move type the `PATH` layer colours a path by. Both ladder segments are one move.
MOVE_GROUND, MOVE_DROP, MOVE_CLIMB, MOVE_JUMP, MOVE_LADDER = 0, 1, 2, 3, 4
--- Each move type's name, as a dump writes it.
---@type table
MOVE_NAMES =
{
	[MOVE_GROUND] = "ground",
	[MOVE_DROP] = "drop",
	[MOVE_CLIMB] = "climb",
	[MOVE_JUMP] = "jump",
	[MOVE_LADDER] = "ladder"
}
--- Each move type's colour, `{ r, g, b }`: the engine's own `Path::Draw` colours, so the layer reads
--- like the engine's.
---@type table
MOVE_COLORS =
{
	[MOVE_GROUND] = { 255, 77, 0 },
	[MOVE_DROP] = { 255, 0, 255 },
	[MOVE_CLIMB] = { 0, 0, 255 },
	[MOVE_JUMP] = { 0, 255, 255 },
	[MOVE_LADDER] = { 0, 255, 0 }
}

local MOVE_OF_SEGMENT =
{
	[SEGMENT_ON_GROUND] = MOVE_GROUND,
	[SEGMENT_DROP_DOWN] = MOVE_DROP,
	[SEGMENT_CLIMB_UP] = MOVE_CLIMB,
	[SEGMENT_JUMP_OVER_GAP] = MOVE_JUMP,
	[SEGMENT_LADDER_UP] = MOVE_LADDER,
	[SEGMENT_LADDER_DOWN] = MOVE_LADDER
}

--- The move type of a path segment type. Another type is refused.
---@param segmentType number A path segment's type, one of the `SEGMENT_` constants.
---@return number move One of the `MOVE_` constants.
function MoveOfSegment (segmentType)
	local move = MOVE_OF_SEGMENT [segmentType]
	if move == nil then error ("not a path segment type: " .. tostring (segmentType), 0) end
	return move
end

-- A report's fields and their types; the optional ones may be nil.
local REPORT_FIELDS =
{
	source = "string",
	strategy = "string",
	start = "vector",
	goal = "vector",
	found = "boolean",
	points = "table", -- { pos, move } from start to end
	areaIds = "table", -- the nav areas along the path
	microseconds = "number",
	computedAt = "number"
}
local REPORT_OPTIONAL =
{
	limits = "table",
	totalCost = "number",
	nodesExpanded = "number",
	explored = "table" -- the cost recorder's, when costs were recorded
}

--- Whether a value is a position: a `{ x, y, z }` table, or an engine `Vector`.
---@param v any The value.
---@return boolean position
function IsVector (v)
	local kind = type (v)
	return (kind == "table" or kind == "userdata" or kind == "Vector") and type (v.x) == "number"
end

local function Checked (fields, name, kind, optional)
	local value = fields [name]
	if value == nil and optional then return nil end
	local fits = kind == "vector" and IsVector (value) or type (value) == kind
	if not fits then error (format ("path report: %s should be a %s, not %s", name, kind, tostring (value)), 2) end
	return value
end

--- Makes a path report from its reporter's fields. A field missing or of the wrong type is the
--- reporter's bug, and refused with an error naming it.
---@param fields table `source`, `strategy`, `start`, `goal`, `found`, `points` (each `{ pos, move }`,
--- start to end), `areaIds`, `microseconds` and `computedAt`; and where known `limits`,
--- `totalCost`, `nodesExpanded` and `explored` (the cost recorder's, where costs were recorded).
---@return table report A new table holding those fields alone.
function NewPathReport (fields)
	local report = {}
	for name, kind in pairs (REPORT_FIELDS) do report [name] = Checked (fields, name, kind, false) end
	for name, kind in pairs (REPORT_OPTIONAL) do report [name] = Checked (fields, name, kind, true) end
	return report
end

local function Round (n)
	return floor (n + 0.5)
end

local MICROSECONDS_PER_MS = 1000

--- The `PATH` layer's lines for a report: the strategy and source, whether the goal was found with
--- its points and cost, the search's time and areas expanded, and its age.
---@param report table A path report, as `NewPathReport` makes it.
---@param now number The time, in seconds.
---@return table lines A new list of four strings.
function PathLines (report, now)
	local outcome = report.found and "Found" or "Goal out of reach, to the closest area"
	local cost = report.totalCost and tostring (Round (report.totalCost)) or "?"
	return
	{
		format ("Path: %s (%s)", report.strategy, report.source),
		format ("%s: %d points, cost %s", outcome, #report.points, cost),
		format ("Search: %.2f ms, %s areas expanded", report.microseconds / MICROSECONDS_PER_MS,
			report.nodesExpanded and tostring (report.nodesExpanded) or "?"),
		format ("Age: %.1f s", now - report.computedAt)
	}
end

-------------------------------------------------------------------------------
-- BEHAVIOR: a Behavior's watcher (games.npc.nextbot Behavior:Watch) that keeps
-- the last few changes and events, worded as nb_debug BEHAVIOR prints them.

--- How many entries a behaviour log keeps, the newest.
BEHAVIOR_LOG_SIZE = 6

--- The name of each type of an action's result, as the engine's `Action::GetTypeName` gives it.
---@type table
RESULT_NAMES =
{
	[Npc.CONTINUE] = "CONTINUE",
	[Npc.CHANGE_TO] = "CHANGE_TO",
	[Npc.SUSPEND_FOR] = "SUSPEND_FOR",
	[Npc.DONE] = "DONE",
	[Npc.SUSTAIN] = "SUSTAIN"
}

--- A behaviour's watcher, which keeps its last few changes and events, worded as the `BEHAVIOR`
--- layer prints them. A change told again at once is folded into one entry, counted.
---@class nextbot2.debug.model.BehaviorLog
---@type nextbot2.debug.model.BehaviorLog
BehaviorLog = {}
BehaviorLog.__index = BehaviorLog

--- Makes a behaviour log, empty.
---@param clock table What stamps each entry: `clock:Now ()`, the time in seconds.
---@param capacity number How many entries it keeps, `BEHAVIOR_LOG_SIZE` for the layer's.
---@return nextbot2.debug.model.BehaviorLog log
function NewBehaviorLog (clock, capacity)
	return setmetatable (
		{
			clock = clock,
			entries = Ring.New (capacity)
		}, BehaviorLog)
end

local function Append (log, text)
	local entries, now = log.entries, log.clock:Now ()
	local last = entries:Newest ()
	if last and last.base == text then
		last.count = last.count + 1
		last.text = format ("%s x%d", text, last.count)
		last.time = now
		return
	end
	entries:Push (
		{
			base = text,
			text = text,
			count = 1,
			time = now
		}
	)
end

--- Logs a change of the stack: an action starting, or an action's result.
---@param resultType number? The result's type, a key of `RESULT_NAMES`; unread for a start.
---@param fromName string The action the result is of, or the one starting.
---@param toName string? The action it changes to or suspends for, where there is one.
---@param reason string? The reason its result gave.
---@param starting boolean? True for an action starting.
---@return nil
function BehaviorLog:Transition (resultType, fromName, toName, reason, starting)
	local text
	if starting then
		text = "STARTING " .. fromName
	else
		text = fromName .. " " .. RESULT_NAMES [resultType]
		if toName then text = text .. " " .. toName end
		if reason then text = text .. ": " .. reason end
	end
	Append (self, text)
end

--- Logs an event the behaviour heard.
---@param name string The event's name.
---@return nil
function BehaviorLog:Event (name)
	Append (self, "EVENT " .. name)
end

--- Its entries, oldest first.
---@return table entries A new list, each `{ time, text }`.
function BehaviorLog:Entries ()
	local list = {}
	for i, entry in ipairs (self.entries:Ordered ()) do
		list [i] =
		{
			time = entry.time,
			text = entry.text
		}
	end
	return list
end

local INDENT = "  "

--- The `BEHAVIOR` layer's lines: the behaviour's name, its stack indented by depth, then the log's
--- entries, each with how long ago it was. A tree of its own in the stack (a bot player's legs)
--- follows its main tree under a line naming it, as `Legs:`.
---@param name string The behaviour's name.
---@param frames table Its stack, as an actor's `DebugStack` gives it: each `{ name, depth, suspended }`,
--- and `root`, its name, on the first frame of a tree of its own.
---@param entries table The log's entries, as `BehaviorLog:Entries` gives them.
---@param now number The time, in seconds.
---@return table lines A new list of strings.
function BehaviorLines (name, frames, entries, now)
	local lines = { "Behavior: " .. name }
	for _, frame in ipairs (frames) do
		if frame.root then lines [#lines + 1] = frame.root .. ":" end
		lines [#lines + 1] = rep (INDENT, frame.depth) .. frame.name .. (frame.suspended and " (suspended)" or "")
	end
	if #entries > 0 then lines [#lines + 1] = "Recent:" end
	for _, entry in ipairs (entries) do
		lines [#lines + 1] = format ("%s%.1f s %s", INDENT, entry.time - now, entry.text)
	end
	return lines
end

-- The two notations of a stack, along its active line (each level's top
-- action, then what that one contains):
-- - OBN, Outermost Behavior Notation, Source's own order: every level,
--   outermost first, in full names. NextSoldier ( StrategyMonitor ( ... ) ).
-- - TDBN, Terminal-Directed Behavior Notation: the terminal first, then
--   back out, without the levels that only pass through to the next one; a
--   passthrough root prefixes the first level shown (WarSoldier::SquadLeader),
--   and short names stand for full ones. DefendPoint ( CPDefender ( WarSoldier::SquadLeader ) ).
-- In both, a level whose top action was suspended over others reads from
-- its bottom up, each superseded action holding the one over it:
-- DefendPoint<SquadRaid>. A superseded passthrough is shown in TDBN, as is
-- the terminal, whatever it is. A stack of more than one tree (a bot
-- player's main tree and its legs', the legs' first frame marked `root`)
-- is each tree's notation, the main one's first, apart:
-- BeachBotPush ( ... ) | LegsFollow ( NextLegs ).

--- What either notation shows for an actor whose stack is empty.
EMPTY_STACK = "(empty)"

-- The trees a stack holds, each a list of its frames: the first from the
-- stack's first frame, another from each frame rooting one of its own.
local function Trees (frames)
	local trees, tree = {}, nil
	for i, frame in ipairs (frames) do
		if i == 1 or frame.root then
			tree = {}
			trees [#trees + 1] = tree
		end
		tree [#tree + 1] = frame
	end
	return trees
end

-- What sets one tree's notation apart from the next.
local TREE_SEPARATOR = " | "

-- The active line's levels, outermost first: each a list of frames, top
-- first, then those buried under it.
local function ActiveLevels (frames)
	local levels = {}
	local first, last = 1, #frames
	while first <= last do
		local depth, level, contained = frames [first].depth, {}, last
		for i = first, last do
			if frames [i].depth == depth then
				if #level == 1 then contained = i - 1 end
				level [#level + 1] = frames [i]
			end
		end
		levels [#levels + 1] = level
		first, last = first + 1, contained
	end
	return levels
end

-- A frame's name in the notation: field, else its full name (the engine's
-- frames, nextbot2.engine.Stack's, carry no short one).
local function Token (frame, field)
	return frame [field] or frame.name
end

local function LevelToken (level, field)
	local token = Token (level [1], field)
	for i = 2, #level do token = Token (level [i], field) .. "<" .. token .. ">" end
	return token
end

-- tokens, innermost (or outermost) first, as A ( B ( C ) ).
local function Nest (tokens)
	local text = tokens [#tokens]
	for i = #tokens - 1, 1, -1 do text = tokens [i] .. " ( " .. text .. " )" end
	return text
end

local function PassesThrough (level)
	return #level == 1 and level [1].passthrough
end

-- Each tree's levels written by notate, apart, the main tree's first.
local function Notation (frames, notate)
	local trees = Trees (frames)
	if #trees == 0 then return EMPTY_STACK end
	local notations = {}
	for i, tree in ipairs (trees) do notations [i] = notate (ActiveLevels (tree)) end
	return concat (notations, TREE_SEPARATOR)
end

--- A stack in OBN, Outermost Behavior Notation, Source's own order: every level of its active line,
--- outermost first, in full names, as `NextSoldier ( StrategyMonitor ( ... ) )`. A level whose top
--- action suspended others reads from its bottom up, as `DefendPoint<SquadRaid>`. A tree of its own
--- in the stack (a bot player's legs) follows its main tree's, after ` | `.
---@param frames table The stack, as an actor's `DebugStack` gives it.
---@return string notation `EMPTY_STACK` for an empty stack.
function Obn (frames)
	return Notation (frames, function (levels)
		local tokens = {}
		for i, level in ipairs (levels) do tokens [i] = LevelToken (level, "name") end
		return Nest (tokens)
	end)
end

--- A stack in TDBN, Terminal-Directed Behavior Notation: the terminal action first, then back out,
--- leaving out the levels that only pass through to the next, in short names. A passthrough root
--- prefixes the first level shown, as `DefendPoint ( CPDefender ( WarSoldier::SquadLeader ) )`. A
--- tree of its own in the stack (a bot player's legs) follows its main tree's, after ` | `.
---@param frames table The stack, as an actor's `DebugStack` gives it.
---@return string notation `EMPTY_STACK` for an empty stack.
function Tdbn (frames)
	return Notation (frames, function (levels)
		local shown = {}
		for i, level in ipairs (levels) do
			if i == #levels or not PassesThrough (level) then shown [#shown + 1] = i end
		end
		local tokens = {}
		for i = #shown, 1, -1 do tokens [#tokens + 1] = LevelToken (levels [shown [i]], "short") end
		if shown [1] ~= 1 then
			tokens [#tokens] = LevelToken (levels [1], "short") .. "::" .. tokens [#tokens]
		end
		return Nest (tokens)
	end)
end

--- What `nb2_behavior_print` shows where the recent changes would be, when nobody watches the
--- behaviour.
UNWATCHED = "Recent: not recorded; turn the BEHAVIOR layer on to keep them"

--- `nb2_behavior_print`'s lines: the title, the stack in TDBN and in OBN, then the `BEHAVIOR`
--- layer's lines, and `UNWATCHED` where nobody watches the behaviour.
---@param title string The first line, which names the actor.
---@param name string The behaviour's name.
---@param frames table Its stack, as an actor's `DebugStack` gives it.
---@param entries table? The log's entries, nil while nobody watches the behaviour.
---@param now number The time, in seconds.
---@return table lines A new list of strings.
function BehaviorReport (title, name, frames, entries, now)
	local lines =
	{
		title,
		"TDBN: " .. Tdbn (frames),
		"OBN: " .. Obn (frames)
	}
	for _, line in ipairs (BehaviorLines (name, frames, entries or {}, now)) do lines [#lines + 1] = line end
	if entries == nil then lines [#lines + 1] = UNWATCHED end
	return lines
end

-------------------------------------------------------------------------------
-- NAV: the areas near the selected NPC

--- How far from the selected actor the `NAV` layer shows nav areas, in units.
NAV_RADIUS = 600
--- The most nav areas the `NAV` layer shows, the nearest.
MAX_NAV_AREAS = 48

--- The nearest items, by their distance.
---@param items table A list, each with a `distance`, which is left alone.
---@param limit number The most items kept.
---@return table nearest A new list, nearest first.
function NearestFirst (items, limit)
	local sorted = {}
	for i, item in ipairs (items) do sorted [i] = item end
	sort (sorted, function (a, b) return a.distance < b.distance end)
	local nearest = {}
	for i = 1, limit < #sorted and limit or #sorted do nearest [i] = sorted [i] end
	return nearest
end

--- An area's label: its id, then its attributes' names, as `#5` for an area with none.
---@param id number The area's id.
---@param attributes table Its attributes' names, a list of strings.
---@return string label
function NavLabel (id, attributes)
	if #attributes == 0 then return "#" .. id end
	return "#" .. id .. " " .. concat (attributes, " ")
end

-------------------------------------------------------------------------------
-- NOTES: the live nav annotations (nav_notes, held by the map's info_annotator) near the
-- selected actor, their radius, kind and whom they bind, and the areas they brief it: closed,
-- priced by a factor, or judged into parts. Decided here; cl.lua only draws it.

--- How far round the selected actor the NOTES layer looks, for notes and briefed areas alike.
NOTES_RADIUS = 1000
--- The most notes the NOTES layer yields, the nearest.
MAX_NOTES = 32
--- The most briefed areas the NOTES layer yields, the nearest.
MAX_BRIEFED_AREAS = 64

--- Why a briefed area is drawn: it is closed to the actor.
BRIEF_CLOSED = "closed"
--- Why a briefed area is drawn: its cost is multiplied by a factor.
BRIEF_FACTOR = "factor"
--- Why a briefed area is drawn: it is judged into the parts the props on it leave.
BRIEF_PARTS = "parts"

--- Each annotation kind's colour, `{ r, g, b }`.
---@type table
NOTE_COLORS =
{
	no_pass     = { 255, 40, 40 },
	avoid_pass  = { 255, 150, 40 },
	prefer_pass = { 60, 220, 120 },
	must_pass   = { 80, 160, 255 }
}
--- Each brief's colour, `{ r, g, b }`, the closed as `no_pass`'s.
---@type table
BRIEF_COLORS =
{
	[BRIEF_CLOSED] = NOTE_COLORS.no_pass,
	[BRIEF_FACTOR] = { 255, 220, 60 },
	[BRIEF_PARTS]  = { 200, 120, 255 }
}

local function SquaredDistance (a, b)
	local dx, dy, dz = a.x - b.x, (a.y or 0) - (b.y or 0), (a.z or 0) - (b.z or 0)
	return dx * dx + dy * dy + dz * dz
end

local function SortedNames (set)
	local names = {}
	for key in pairs (set) do names [#names + 1] = tostring (key) end
	sort (names)
	return concat (names, ", ")
end

local function Count (set)
	local count = 0
	for _ in pairs (set) do count = count + 1 end
	return count
end

-- Whom a note's parsed filter binds, as words: nil binds every actor.
local function Bound (filter)
	if filter == nil then return "every bot" end
	local parts = {}
	if filter.classes then parts [#parts + 1] = "classes " .. SortedNames (filter.classes) end
	if filter.players then parts [#parts + 1] = "players" end
	if filter.teams then parts [#parts + 1] = "teams " .. SortedNames (filter.teams) end
	if filter.entities then
		local count = Count (filter.entities)
		parts [#parts + 1] = count .. (count == 1 and " entity" or " entities")
	end
	return concat (parts, "; ")
end

local function Drawn (note, binds, now)
	return
	{
		kind   = note.kind,
		pos    = note.pos,
		radius = note.radius,
		factor = note.factor,
		name   = note.name,
		reason = note.reason,
		binds  = binds,
		bound  = Bound (note.filter),
		life   = note.expires and note.expires - now or nil
	}
end

-- The briefed areas within radius of origin, nearest first, then by id, at most
-- MAX_BRIEFED_AREAS, each once with every brief it is under in the order closed, factor, parts
-- (its brief the first); an area centerOf finds no longer is left out.
local function Briefed (told, origin, radius, centerOf)
	local byId, reach = {}, radius * radius
	local function Add (id, brief, factor)
		local area = byId [id]
		if area == nil then
			local center = centerOf (id)
			if center == nil then return end
			local distance = SquaredDistance (center, origin)
			if distance > reach then return end
			area = { id = id, briefs = {}, center = center, distance = distance }
			byId [id] = area
		end
		area.briefs [#area.briefs + 1] = brief
		if factor then area.factor = factor end
	end
	for id in pairs (told.closed) do Add (id, BRIEF_CLOSED) end
	for id, factor in pairs (told.factors) do Add (id, BRIEF_FACTOR, factor) end
	for id in pairs (told.parts or {}) do Add (id, BRIEF_PARTS) end
	local areas = {}
	for _, area in pairs (byId) do areas [#areas + 1] = area end
	sort (areas, function (a, b)
		if a.distance ~= b.distance then return a.distance < b.distance end
		return a.id < b.id
	end)
	local kept = {}
	for i = 1, MAX_BRIEFED_AREAS < #areas and MAX_BRIEFED_AREAS or #areas do
		local area = areas [i]
		kept [i] =
		{
			id     = area.id,
			brief  = area.briefs [1],
			briefs = area.briefs,
			factor = area.factor,
			center = area.center
		}
	end
	return kept
end

--- What the NOTES layer draws of an actor: the notes within `radius` of it, nearest first, each
--- with whether it binds the actor, and the areas within `radius` its brief closes, prices by a
--- factor or judges into parts. Nothing where the map has no annotator. A note is yielded as
--- `{ kind, pos, radius, factor, name, reason, binds, bound, life }` and an area, once however
--- many briefs it is under, as `{ id, brief, briefs, factor, center }`: `briefs` every one in
--- the order closed, factor, parts, and `brief` the first of them, which colours it.
---@param annotator table? The map's annotator (`FindAt`, `BriefBot`), or nil where it has none.
---@param bot any The actor, as the annotator's `Filter` and `BriefBot` take it.
---@param origin table Where the actor stands, a `{ x, y, z }` point or a `Vector`.
---@param radius number How far round it to look.
---@param centerOf function `centerOf (id)`: a nav area's centre, or nil where the mesh has none.
---@param now number The time, in seconds, a note's life is measured to.
---@return table? drawn `{ notes, areas }`, or nil with no annotator.
function Annotations (annotator, bot, origin, radius, centerOf, now)
	if annotator == nil then return nil end
	local found = annotator:FindAt (origin, radius)
	local binding = {}
	for note in found:Filter (bot) do binding [note] = true end
	local notes = {}
	for note in found do
		if #notes >= MAX_NOTES then break end
		notes [#notes + 1] = Drawn (note, binding [note] == true, now)
	end
	return
	{
		notes = notes,
		areas = Briefed (annotator:BriefBot (bot), origin, radius, centerOf)
	}
end

local function Factor (factor)
	return format ("x%.3g", factor)
end

--- A note's label: its kind, factor, radius and name, whom it binds, whether it binds the
--- selected actor, and its life left.
---@param note table A note as `Annotations` yields it.
---@return string label
function NoteLabel (note)
	local head = { note.kind }
	if note.factor then head [#head + 1] = Factor (note.factor) end
	head [#head + 1] = "r" .. Round (note.radius)
	if note.name then head [#head + 1] = tostring (note.name) end
	local label = concat (head, " ") .. ": " .. note.bound .. ", " .. (note.binds and "binds it" or "not it")
	if note.life then label = label .. format (", %.1f s", note.life) end
	return label
end

--- A briefed area's label: its id and every brief it is under, as `#5 closed, parts`.
---@param area table An area as `Annotations` yields it.
---@return string label
function BriefLabel (area)
	local whys = {}
	for i, brief in ipairs (area.briefs) do
		whys [i] = brief == BRIEF_FACTOR and Factor (area.factor) or brief
	end
	return "#" .. area.id .. " " .. concat (whys, ", ")
end

-------------------------------------------------------------------------------
-- The dump (nb2_dump): the selected NPC's last search as JSON, under
-- the data folder.

--- The folder under `garrysmod/data/` that `nb2_dump` writes to.
DUMP_DIR = "nb2"

--- The file a dump is written to: `nb2/<map>_<index>_<stamp>.json`, under the data folder.
---@param map string The map's name.
---@param entIndex number The actor's entity index.
---@param stamp number When it is written, as `os.time ()` gives it.
---@return string path
function DumpPath (map, entIndex, stamp)
	return format ("%s/%s_%d_%d.json", DUMP_DIR, map, entIndex, stamp)
end

local function Point (v)
	return
	{
		x = v.x,
		y = v.y,
		z = v.z
	}
end

local function PlainFields (t)
	local plain = {}
	for k, v in pairs (t or {}) do
		local kind = type (v)
		if kind == "number" or kind == "string" or kind == "boolean" then plain [k] = v end
	end
	return plain
end

--- What `nb2_dump` writes of the selected actor's last path search, a table to encode as JSON: the map,
--- the actor, the request (start, goal, strategy, source, limits), the result (whether found, its
--- cost, its points with their moves by name, its areas), the search (its time, the areas expanded
--- and those explored, where its costs were recorded) and when it was computed.
---@param npc table The actor: `{ map, index, class, variant }`.
---@param report table Its last path report, as `NewPathReport` makes it.
---@return table document A new table of plain values.
function DumpDocument (npc, report)
	local points = {}
	for i, point in ipairs (report.points) do
		local p = Point (point.pos)
		p.move = MOVE_NAMES [point.move]
		points [i] = p
	end
	local explored = {}
	for i, area in ipairs (report.explored or {}) do
		explored [i] =
		{
			id = area.id,
			cost = area.cost,
			impassable = area.impassable
		}
	end
	local areaIds = {}
	for i, id in ipairs (report.areaIds) do areaIds [i] = id end
	return
	{
		map = npc.map,
		npc =
		{
			index = npc.index,
			class = npc.class,
			variant = npc.variant
		},
		request =
		{
			start = Point (report.start),
			goal = Point (report.goal),
			strategy = report.strategy,
			source = report.source,
			limits = PlainFields (report.limits)
		},
		result =
		{
			found = report.found,
			totalCost = report.totalCost,
			points = points,
			areaIds = areaIds
		},
		search =
		{
			microseconds = report.microseconds,
			nodesExpanded = report.nodesExpanded,
			costsRecorded = report.explored ~= nil,
			explored = explored
		},
		computedAt = report.computedAt
	}
end
