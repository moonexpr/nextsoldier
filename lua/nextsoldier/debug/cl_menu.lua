-- The bot context menu (nextsoldier.debug), after Sandcastle's wetsands (cl_nb_menu.lua):
-- hold the context menu key (C) and right-click any NextSoldier bot
-- (base_nextbot2 and every class derived from it) for "Select NPC for
-- Debug" and "Debug NPC", for superadmins (wire.lua's Allowed). Every entry runs
-- a nextsoldier_nb_* command naming the bot by its entity index:
-- - select it (COST, NAV and MARKS draw the selected bot; a check marks it);
-- - in Debug NPC: print its behavior to the console (its action stack in both
--   notations and its recent changes), and the layers, which the server turns
--   on and off (their state comes back as NextSoldierDebugState, from cl.lua).
local Debug = nextsoldier.debug.model
-- Sandbox's properties, which this may load before
require("properties")

local LAYER_LABELS = {
	[Debug.PATH] = "Paths: each bot's last path search",
	[Debug.COST] = "Search cost: this bot's explored areas",
	[Debug.BEHAVIOR] = "Behavior: each bot's action stack",
	[Debug.LOOK_AT] = "Look at: where each bot's head turns",
	[Debug.VISION] = "Vision: each bot's field of view, sightings and enemy",
	[Debug.NAV] = "Nav areas near this bot",
	[Debug.MARKS] = "Marks: when something stepped in on this bot",
}
local EVERY_BOT_LAYERS = { Debug.PATH, Debug.BEHAVIOR, Debug.LOOK_AT, Debug.VISION }
-- The layers drawn for the selected bot alone: turning one on from a bot's
-- menu selects that bot.
local SELECTED_LAYERS = { Debug.COST, Debug.NAV, Debug.MARKS }

-- What the server last said this player's view shows.
local layers, selected = {}, Debug.NO_SELECTION
hook.Add("NextSoldierDebugState", "nextsoldier.debug_menu", function(shown, index)
	layers, selected = shown, index
end)

local function Check(menu, label, on, run)
	local option = menu:AddOption(label, run)
	option:SetChecked(on)
	return option
end

local function LayerOption(menu, layer)
	Check(menu, LAYER_LABELS[layer], layers[layer] == true, function()
		RunConsoleCommand("nextsoldier_nb_debug", layer)
	end)
end

-- Checked while the layer is on and this bot selected; turning it on selects
-- this bot first.
local function SelectedLayerOption(menu, layer, index)
	local on = layers[layer] == true
	Check(menu, LAYER_LABELS[layer], on and selected == index, function()
		if selected ~= index then RunConsoleCommand("nextsoldier_nb_select", tostring(index)) end
		if not on or selected == index then RunConsoleCommand("nextsoldier_nb_debug", layer) end
	end)
end

local function ToggleSelection(index)
	RunConsoleCommand("nextsoldier_nb_select", tostring(selected == index and Debug.NO_SELECTION or index))
end

local function DebugMenu(menu, index)
	menu:AddOption("Print behavior to console", function()
		RunConsoleCommand("nextsoldier_nb_behavior_print", tostring(index))
	end)
	menu:AddOption("Dump last path search (data/nextsoldier_nb)", function()
		if selected ~= index then RunConsoleCommand("nextsoldier_nb_select", tostring(index)) end
		RunConsoleCommand("nextsoldier_nb_dump")
	end)
	menu:AddSpacer()
	for _, layer in ipairs(EVERY_BOT_LAYERS) do LayerOption(menu, layer) end
	for _, layer in ipairs(SELECTED_LAYERS) do SelectedLayerOption(menu, layer, index) end
	menu:AddSpacer()
	menu:AddOption("All layers off", function()
		RunConsoleCommand("nextsoldier_nb_debug", "OFF")
	end)
end

-- A NextSoldier bot: base_nextbot2, or a class derived from it.
local function Filter(_, ent, ply)
	return IsValid(ent) and scripted_ents.IsBasedOn(ent:GetClass(), "base_nextbot2") and nextsoldier.debug.wire.Allowed(ply)
end

properties.Add("nextsoldier_nb_select", {
	MenuLabel = "Select NPC for Debug",
	MenuIcon = "icon16/zoom.png",
	Order = 8999,
	Type = "toggle",
	Filter = Filter,
	Checked = function(_, ent) return selected == ent:EntIndex() end,
	Action = function(_, ent) ToggleSelection(ent:EntIndex()) end,
})

properties.Add("nextsoldier_nb_debug_menu", {
	MenuLabel = "Debug NPC",
	MenuIcon = "icon16/bug.png",
	Order = 9000,
	Filter = Filter,
	Action = function() end,
	MenuOpen = function(_, option, ent)
		DebugMenu(option:AddSubMenu(), ent:EntIndex())
	end,
})
