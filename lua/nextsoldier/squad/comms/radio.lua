-- A squad's radio: how its members know where to go, when to move in, fall back, regroup. Its
-- leader holds the channel: it speaks to its director (DIRECTOR: Overwatch, for the Combine), to the
-- whole squad (SQUAD) or to one member; a member speaks only to its leader, and the director only to
-- the leader. CALLS are what is said, a call with %s naming who it is about.
local error, format, tostring, setmetatable = error, string.format, tostring, setmetatable
local pairs = pairs
module ("nextsoldier.squad.comms.radio")

--- Who may be spoken to or from beside a member: `DIRECTOR`, the squad's director, and `SQUAD`, the
--- whole squad, which is only spoken to.
DIRECTOR, SQUAD = "director", "squad"

--- What can be said, by call: each call's words, `%s` in them naming who the call is about. The
--- director's answers are its calls `VACATE`, `DEFEND`, `ATTACK` and `STANDBY`.
---@type table
CALLS =
{
	STATUS = "Status report.",
	ALL_CLEAR = "All clear.",
	CONTACT = "Contact!",
	LOST = "Lost contact with %s.",
	STACK_UP = "Stack up, prepare to move.",
	MOVE_IN = "Move in!",
	NOW = "Now!",
	FALL_BACK = "Fall back!",
	ROOM_CLEAR = "Room clear!",
	REQUEST_VACATE = "Requesting clearance to vacate.",
	TAKE_PATROL = "Take over the patrol.",
	COPY = "Copy.",
	-- the director's answers (nextsoldier.squad.interactions.director), by their kind
	VACATE = "Clear to vacate.",
	DEFEND = "Negative. Hold the location.",
	ATTACK = "Negative. Assault the next room.",
	STANDBY = "Negative. Stand by."
}

-- Each call's words, back to the call: a line said aloud is its call.
local BY_LINE = {}
for call, words in pairs (CALLS) do BY_LINE [words] = call end

-- Each order's channel, gone with the order.
local channels = setmetatable ({}, { __mode = "k" })

--- The order's channel: every call said on it, oldest first. It goes with the order.
---@param order table The order.
---@return table channel The entries, `{ from, to, call, text }`s, a list.
function Calls (order)
	local channel = channels [order]
	if not channel then
		channel = {}
		channels [order] = channel
	end
	return channel
end

--- Says a call on the order's channel. An unknown call, a member speaking to anyone but its leader,
--- and the director speaking to anyone but the leader each raise an error, which is our bug.
---@param order table The order.
---@param from table|string Who speaks: a member, or `DIRECTOR`.
---@param to table|string Who is spoken to: a member, `DIRECTOR` or `SQUAD`.
---@param call string The call, a key of `CALLS`.
---@param ... string What fills the call's `%s`, who it is about.
---@return table entry `{ from, to, call, text }`, kept on the channel.
function Say (order, from, to, call, ...)
	local words = CALLS [call]
	if not words then error ("no squad call " .. tostring (call), 2) end
	if from ~= order.leader and to ~= order.leader then
		error (from == DIRECTOR and "the director speaks only to the squad's leader" or "a member speaks only to its leader", 2)
	end
	local entry = { from = from, to = to, call = call, text = format (words, ...) }
	local channel = Calls (order)
	channel [#channel + 1] = entry
	return entry
end

--- Keeps a line the leggings call out aloud (their `FALL_BACK_LINE`, `SIGNAL_LINE` and `CLEAR_LINE`)
--- on the order's channel, as a call from the leader to the squad.
---@param order table|nil The order, or nil for none.
---@param from table Who calls it out.
---@param line string The words called out.
---@return table|nil entry `{ from, to, call, text }`, or nil where the line is no call or there is no
--- order.
function Line (order, from, line)
	local call = BY_LINE [line]
	if not (call and order) then return nil end
	local entry = { from = from, to = SQUAD, call = call, text = line }
	local channel = Calls (order)
	channel [#channel + 1] = entry
	return entry
end
