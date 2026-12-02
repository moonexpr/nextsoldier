#!/usr/bin/env python3
"""Draws docs/img/action-layout.svg: Action<CLuaNextBot> and our LuaAction as a
memory map, from the offsets in native/src/memory/layout.rs. Run from the repo root."""
from html import escape

TALL, ROW, TOP, X_OFF, X_BOX, W_BOX, X_NOTE = {0, 1, 16, 17, 18}, 26, 74, 118, 128, 360, 524

# (offset, name, type, kind): kind is engine, ours, lua, pad
FIELDS = [
    (0x00, "vtable", "*const usize", "ours"),
    (0x08, "query_vtable", "*const usize", "ours"),
    (0x10, "behavior", "*mut c_void", "engine"),
    (0x18, "parent", "*mut Action", "engine"),
    (0x20, "child", "*mut Action", "engine"),
    (0x28, "buried", "*mut Action", "engine"),
    (0x30, "covering", "*mut Action", "engine"),
    (0x38, "actor", "*mut c_void", "engine"),
    (0x40, "event.kind", "i32  + 4 pad", "engine"),
    (0x48, "event.action", "*mut Action", "engine"),
    (0x50, "event.reason", "*const c_char", "engine"),
    (0x58, "event.priority", "i32  + 4 pad", "engine"),
    (0x60, "started", "bool", "engine"),
    (0x61, "suspended", "bool", "engine"),
    (0x62, "padding", "6 bytes", "pad"),
    None,  # the end of the engine's object
    (0x68, "id", "u32  + 4 pad", "lua"),
    (0x70, "state", "u64", "ours"),
    (0x78, "ended", "bool + 7 pad", "ours"),
]

# (first row, last row, text lines, kind)
NOTES = [
    (0, 0, ["our clone of Action's 91-slot vtable:", "11 slots ours, 9 of them calling Lua through pcall"], "ours"),
    (1, 1, ["our clone of the 9-slot IContextualQuery:", "ShouldHurry, ShouldRetreat answered by Lua"], "ours"),
    (2, 7, ["the engine's links, written by its template code", "(InvokeUpdate, ApplyResult: SuspendFor, ChangeTo,", "Done); engine.Insert sets parent and child once"], "engine"),
    (8, 11, ["EventResult (0x20): an event's pending result,", "kept until the next update makes it;", "a reason is interned for good (engine.rs L128)"], "engine"),
    (12, 14, ["the engine's flags: engine.End reads started,", "IsSuspended answers Lua with suspended"], "engine"),
    (16, 16, ["the slot of its Lua table: the registry's", "nextbot2.engine.actions[id*2] = table, [id*2+1] = me"], "lua"),
    (17, 17, ["a native kind's own state", "(TacticalMonitor: never_retreats)"], "ours"),
    (18, 18, ["engine.End already ran OnEnd:", "the destructor's own does not run it again"], "ours"),
]

STYLE = """
  <style>
    /* one palette for light and dark pages alike, as architecture-shape.svg */
    .t { fill: #6e7781; font-size: 12px; font-weight: 600; }
    .dim { fill: #6e7781; font-size: 11px; }
    .head { fill: #6e7781; font-size: 15px; font-weight: 700; }
    .off { fill: #6e7781; font-size: 12px; text-anchor: end; }
    .engine { fill: rgba(128, 128, 128, 0.10); stroke: rgba(128, 128, 128, 0.55); }
    .ours { fill: rgba(217, 105, 43, 0.14); stroke: #d9692b; }
    .lua { fill: rgba(65, 132, 228, 0.14); stroke: #4184e4; }
    .pad { fill: url(#hatch); stroke: rgba(128, 128, 128, 0.55); }
    .hatchline { stroke: rgba(128, 128, 128, 0.45); stroke-width: 1; }
    .br-engine { stroke: rgba(128, 128, 128, 0.75); fill: none; stroke-width: 1.5; }
    .br-ours { stroke: #d9692b; fill: none; stroke-width: 1.5; }
    .br-lua { stroke: #4184e4; fill: none; stroke-width: 1.5; }
    .n-engine { fill: #6e7781; font-size: 11px; }
    .n-ours { fill: #d9692b; font-size: 11px; }
    .n-lua { fill: #4184e4; font-size: 11px; }
    .cut { stroke: #6e7781; stroke-width: 1.5; stroke-dasharray: 6 4; }
  </style>"""


def row_height(i):
    """Row i's height: the cut is half a row, a row with a note of two lines taller."""
    if FIELDS[i] is None:
        return ROW // 2 + 6
    return ROW + 12 if i in TALL else ROW


def row_y(i):
    """The top of row i."""
    return TOP + sum(row_height(j) for j in range(i))


def main():
    end = row_y(len(FIELDS))
    height = end + 104
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 980 {height}" width="980" height="{height}" '
           'font-family="ui-monospace, SFMono-Regular, Menlo, Consolas, monospace" role="img" aria-labelledby="title desc">',
           '  <title id="title">Action&lt;CLuaNextBot&gt; and LuaAction in memory</title>',
           '  <desc id="desc">The engine\'s Action is 0x68 bytes: two vtables we clone, six links and a pending event result the engine writes, and two flags. Our LuaAction appends id, the slot of its Lua table; state, a native kind\'s own; and ended. 0x80 bytes in all.</desc>',
           STYLE,
           '  <defs><pattern id="hatch" width="6" height="6" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">'
           '<line class="hatchline" x1="0" y1="0" x2="0" y2="6"/></pattern></defs>',
           '  <text class="head" x="20" y="34">LuaAction (0x80) = Action&lt;CLuaNextBot&gt; (0x68) + ours</text>',
           '  <text class="dim" x="20" y="54">win64 server.dll, as #[repr(C)] in native/src/memory/layout.rs; one row is one 8-byte word unless noted</text>']
    for i, field in enumerate(FIELDS):
        y = row_y(i)
        if field is None:
            mid = y + (ROW // 2 + 6) // 2
            out.append(f'  <line class="cut" x1="{X_BOX - 4}" y1="{mid}" x2="{X_BOX + W_BOX + 4}" y2="{mid}"/>')
            out.append(f'  <text class="off" x="{X_OFF}" y="{mid + 4}">0x68</text>')
            out.append(f'  <text class="dim" x="{X_NOTE - 20}" y="{mid + 4}">end of the engine\'s object: it never reads past here</text>')
            continue
        off, name, typ, kind = field
        h = row_height(i)
        base = y + h // 2 + 4
        out.append(f'  <rect class="{kind}" x="{X_BOX}" y="{y + 2}" width="{W_BOX}" height="{h - 4}" rx="3"/>')
        out.append(f'  <text class="off" x="{X_OFF}" y="{base}">0x{off:02X}</text>')
        out.append(f'  <text class="t" x="{X_BOX + 12}" y="{base}">{escape(name)}</text>')
        out.append(f'  <text class="dim" x="{X_BOX + 184}" y="{base}">{escape(typ)}</text>')
    out.append(f'  <text class="off" x="{X_OFF}" y="{end + 14}">0x80</text>')
    out.append(f'  <text class="dim" x="{X_BOX + 12}" y="{end + 14}">size: 0x80 by repr(C) rules; not asserted</text>')
    # the two spans, left of the offsets
    for x, first, last, label in ((40, 0, 14, "Action<CLuaNextBot>  0x68"), (20, 0, len(FIELDS) - 1, "LuaAction  0x80")):
        y0, y1 = row_y(first) + 2, row_y(last + 1) - 2
        out.append(f'  <path class="br-engine" d="M{x + 8},{y0} H{x} V{y1} H{x + 8}"/>')
        mid = (y0 + y1) // 2
        out.append(f'  <text class="dim" transform="translate({x - 4},{mid}) rotate(-90)" text-anchor="middle">{escape(label)}</text>')
    for first, last, lines, kind in NOTES:
        y0, y1 = row_y(first) + 4, row_y(last + 1) - 4
        bx = X_BOX + W_BOX + 12
        out.append(f'  <path class="br-{kind}" d="M{bx},{y0} H{bx + 8} V{y1} H{bx}"/>')
        mid = (y0 + y1) / 2
        top = mid - (len(lines) - 1) * 7 + 4
        for k, line in enumerate(lines):
            out.append(f'  <text class="n-{kind}" x="{X_NOTE}" y="{top + k * 14:.0f}">{escape(line)}</text>')
    ly = end + 46
    for x, kind, text in ((20, "engine", "the engine's: it writes them"), (290, "ours", "ours: Rust sets them"),
                          (520, "lua", "ours, naming Lua's"), (740, "pad", "padding")):
        out.append(f'  <rect class="{kind}" x="{x}" y="{ly}" width="18" height="14" rx="3"/>')
        out.append(f'  <text class="dim" x="{x + 26}" y="{ly + 11}">{text}</text>')
    out.append(f'  <text class="dim" x="20" y="{ly + 40}">Offsets asserted by layout.rs\'s tests: every Action field and its size (0x68), EventResult\'s, and LuaAction.id (0x68).</text>')
    out.append('</svg>')
    with open("docs/img/action-layout.svg", "w") as f:
        f.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
