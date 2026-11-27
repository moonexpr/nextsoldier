-- Modules on their way out of NextSoldier: each warns once, on the first call of anything it
-- publishes, and keeps working until it is removed (by REMOVAL). Itself removed with them.
--
--   Mark(module, name, instead[, warn])   module's functions wrapped so the first call of any
--                                         tells warn (default: the console, in amber) the
--                                         module's name, REMOVAL, instead and the caller's place
local getinfo, format, pairs, type = debug.getinfo, string.format, pairs, type
local print, MsgC, Color = print, MsgC, Color
module ("nextsoldier.deprecated")

REMOVAL = "2026-12-01"

local function Console (text)
	if MsgC and Color then return MsgC (Color (255, 180, 0), text, "\n") end
	print (text)
end

function Mark (m, name, instead, warn)
	warn = warn or Console
	local warned = false
	-- level: the caller of the wrapped function, seen from here (1 is Warn, 2 its wrapper)
	local function Warn (level)
		if warned then return end
		warned = true
		local caller = getinfo (level, "Sl")
		local place = caller and format ("%s:%d", caller.short_src, caller.currentline) or "an unknown place"
		warn (format ("%s is deprecated and leaves NextSoldier by %s: %s (first called from %s)", name, REMOVAL,
			instead, place))
	end
	local wrapped = {}
	for key, value in pairs (m) do
		if type (value) == "function" then
			wrapped [key] = function (...)
				Warn (3)
				return value (...)
			end
		end
	end
	for key, value in pairs (wrapped) do m [key] = value end
end
