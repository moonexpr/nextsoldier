-- The actor context menu (nextbot2.debug): hold the context menu key (C) and right-click any
-- actor (base_nextbot2 and every class derived from it, or a bot player, which a host may run
-- as one: nextbot2.debug.subjects) for "Select NPC for Debug" and "Debug NPC", for
-- superadmins (wire.lua's Allowed). Every entry runs an nb2_* command naming the actor by its
-- entity index:
-- - select it (COST, NAV, NOTES and MARKS draw the selected actor; a check marks it);
-- - in Debug NPC: print its behavior to the console (its action stack in both
--   notations and its recent changes), and the layers (the custom slots a library claimed by
--   their labels), which the server turns
--   on and off (their state comes back as NextBot2DebugState, from cl.lua).
-- A host adds its own entries to Debug NPC through NextBot2DebugMenu(menu, index), and builds
-- these menus elsewhere (a list of its actors) with nextbot2.debug.menu's SelectOption(menu,
-- index) and DebugMenu(menu, index).
local Debug = nextbot2.debug.model
-- Sandbox's properties, which this may load before
require("properties")

local LAYER_LABELS = {
	[Debug.PATH] = "Paths: each bot's last path search",
	[Debug.COST] = "Search cost: this bot's explored areas",
	[Debug.BEHAVIOR] = "Behavior: each bot's action stack",
	[Debug.LOOK_AT] = "Look at: where each bot's head turns",
	[Debug.VISION] = "Vision: each bot's field of view, sightings and enemy",
	[Debug.NAV] = "Nav areas near this bot",
	[Debug.NOTES] = "Annotations: the nav notes near this bot and what they brief it",
	[Debug.MARKS] = "Marks: when something stepped in on this bot",
}
local EVERY_BOT_LAYERS = { Debug.PATH, Debug.BEHAVIOR, Debug.LOOK_AT, Debug.VISION }
-- The layers drawn for the selected actor alone: turning one on from an actor's
-- menu selects that actor.
local SELECTED_LAYERS = { Debug.COST, Debug.NAV, Debug.NOTES, Debug.MARKS }

-- What the server last said this player's view shows.
local layers, selected = {}, Debug.NO_SELECTION
hook.Add("NextBot2DebugState", "nextbot2.debug_menu", function(shown, index)
	layers, selected = shown, index
end)

local function Check(menu, label, on, run)
	local option = menu:AddOption(label, run)
	option:SetChecked(on)
	return option
end

local function LayerOption(menu, layer)
	Check(menu, LAYER_LABELS[layer], layers[layer] == true, function()
		RunConsoleCommand("nb2_debug", layer)
	end)
end

-- Checked while the layer is on and this actor selected; turning it on selects
-- this actor first.
local function SelectedLayerOption(menu, layer, index)
	local on = layers[layer] == true
	Check(menu, LAYER_LABELS[layer], on and selected == index, function()
		if selected ~= index then RunConsoleCommand("nb2_debug_select", tostring(index)) end
		if not on or selected == index then RunConsoleCommand("nb2_debug", layer) end
	end)
end

local function ToggleSelection(index)
	RunConsoleCommand("nb2_debug_select", tostring(selected == index and Debug.NO_SELECTION or index))
end

local function SelectOption(menu, index)
	local option = Check(menu, "Select NPC for Debug", selected == index, function() ToggleSelection(index) end)
	option:SetIcon("icon16/zoom.png")
	return option
end

local function DebugMenu(menu, index)
	menu:AddOption("Print behavior to console", function()
		RunConsoleCommand("nb2_behavior_print", tostring(index))
	end)
	menu:AddOption("Dump last path search (data/nb2)", function()
		if selected ~= index then RunConsoleCommand("nb2_debug_select", tostring(index)) end
		RunConsoleCommand("nb2_dump")
	end)
	menu:AddSpacer()
	for _, layer in ipairs(EVERY_BOT_LAYERS) do LayerOption(menu, layer) end
	-- the custom slots a library claimed, each by its label
	for _, claim in ipairs(Debug.Claims()) do
		Check(menu, claim.label, layers[claim.slot] == true, function()
			RunConsoleCommand("nb2_debug", claim.slot)
		end)
	end
	for _, layer in ipairs(SELECTED_LAYERS) do SelectedLayerOption(menu, layer, index) end
	menu:AddSpacer()
	menu:AddOption("All layers off", function()
		RunConsoleCommand("nb2_debug", "OFF")
	end)
	hook.Run("NextBot2DebugMenu", menu, index)
end

nextbot2.debug.menu = { SelectOption = SelectOption, DebugMenu = DebugMenu }

-- An actor: base_nextbot2 or a class derived from it, or a bot player.
local function Filter(_, ent, ply)
	if not IsValid(ent) then return false end
	local bot = scripted_ents.IsBasedOn(ent:GetClass(), "base_nextbot2") or ent:IsPlayer() and ent:IsBot()
	return bot and nextbot2.debug.wire.Allowed(ply)
end

properties.Add("nb2_debug_select", {
	MenuLabel = "Select NPC for Debug",
	MenuIcon = "icon16/zoom.png",
	Order = 8999,
	Type = "toggle",
	Filter = Filter,
	Checked = function(_, ent) return selected == ent:EntIndex() end,
	Action = function(_, ent) ToggleSelection(ent:EntIndex()) end,
})

properties.Add("nb2_debug_menu", {
	MenuLabel = "Debug NPC",
	MenuIcon = "icon16/bug.png",
	Order = 9000,
	Filter = Filter,
	Action = function() end,
	MenuOpen = function(_, option, ent)
		DebugMenu(option:AddSubMenu(), ent:EntIndex())
	end,
})
