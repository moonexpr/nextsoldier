#!/usr/bin/env python3
"""Lists every table in lua/ that carries methods and is no export, with what reaches it: a public function returning it, a port naming its methods, a page of docs/reference naming them."""
#   classify.py [--root PATH] [--json]
# Reads the source through .workbench/bin/reference_source.py. Writes nothing; print to results/ yourself.
import argparse
import json
import re
import sys
from collections import OrderedDict
from pathlib import Path

HERE = Path(__file__).resolve().parent

# The owners the reference already lists as exports: methods sections (`<!-- reference: methods X -->`),
# GMod's own conventions (an entity's ENT, a bot class's BOT, a tool's TOOL) and the console tables.
EXPORT_OWNERS = {"ENT", "BOT", "TOOL", "COMMANDS", "LocoMeta", "navmesh", "CNavArea", "CNavLadder", "path", "player"}
# What the engine and the action protocol call on an action, owed no row (plan section 2.2, "Action").
HOOK = re.compile(r"^(On[A-Z]\w*|Should[A-Z]\w*|Update|Init|InitialContainedAction)$")
# A table made as an action outside nextbot2.behavior.action's Extend: a registry's Register, a monitor.
ACTION_LINE = re.compile(r"^\s*(?:local\s+)?([A-Za-z_]\w*)\s*=\s*.*\b(?:Register|Monitor|Passthrough|Extend)\s*\(")
FUNCTION_HEADER = re.compile(r"^(\s*)(local\s+)?function\s+([A-Za-z_][\w.:]*)\s*\(")
COMMENT = re.compile(r"^\s*--")
CODE_SPAN = re.compile(r"`([^`\n]+)`")


def constructor_patterns(owner):
    o = re.escape(owner)
    return [
        re.compile(r"setmetatable\s*\(.*,\s*%s\s*\)" % o),
        re.compile(r"setmetatable\s*\(.*__index\s*=\s*%s\b" % o),
        re.compile(r"\breturn\s+%s\s*(?:end)?\s*$" % o),
        re.compile(r"\b(?:New|Construct|Extend)\s*\(\s*%s\b" % o),
        re.compile(r"\bNew\w+\s*\(\s*%s\b" % o),  # a maker of the file's own, as group_identity's NewOrder
        re.compile(r"\b%s\s*[.:]\s*New\s*\(" % o),
    ]


LIST_HEAD = re.compile(r"^\s*(?:local\s+)?([A-Z][A-Z_]*|\[[A-Z][A-Z_]*\])\s*=\s*\{")
METHOD_NAME = re.compile(r'"([A-Z][A-Za-z_]*)"')


def read_name_lists(lines):
    """Port-like lists that are no Port.New: a capitalised constant (or a `[KEY] =` entry of one) holding method
    names, as nextbot2.components.INTERFACES and retreat_search's MESH are. Yields (line, name, names)."""
    for index, line in enumerate(lines):
        head = LIST_HEAD.match(line)
        if not head:
            continue
        depth, names = 0, []
        for at in range(index, len(lines)):
            text = lines[at].split("--")[0] if at > index else line[head.end() - 1:].split("--")[0]
            for char in text:
                depth += {"{": 1, "}": -1}.get(char, 0)
            names += METHOD_NAME.findall(text)
            if depth <= 0:
                break
        if len(names) >= 2:
            yield index + 1, head.group(1), set(names)


def call_text(lines, index):
    """The line, and where it opens a setmetatable call, the call whole on one line (it may span several)."""
    line = lines[index]
    at = line.find("setmetatable")
    if at < 0:
        return line
    depth, joined = 0, []
    for text in [line[at:]] + lines[index + 1:index + 40]:
        code = text.split("--")[0]
        joined.append(code.strip())
        depth += code.count("(") - code.count(")") + code.count("{") - code.count("}")
        if depth <= 0 and "(" in "".join(joined):
            break
    return " ".join(joined)


def enclosing_function(lines, index):
    indent = len(lines[index]) - len(lines[index].lstrip())
    for at in range(index, -1, -1):
        header = FUNCTION_HEADER.match(lines[at])
        if header and (len(header.group(1)) < indent or at == index):
            return header.group(3), at + 1, bool(header.group(2)), len(header.group(1))
    return None


def is_public_function(lines, line, module, text):
    """Whether the function whose header is at line is one a caller outside the file reaches: a module's global, or
    a member of an export (ENT, BOT, a methods section's table) or of a module's global table."""
    header = FUNCTION_HEADER.match(lines[line - 1])
    if not header or header.group(2):
        return False
    owner, _, name = re.split(r"([.:])", header.group(3), maxsplit=1)[0], None, header.group(3)
    if owner == name:
        return bool(module) and not name.startswith("_")
    if owner in EXPORT_OWNERS:
        return True
    return bool(module) and not re.search(r"^\s*local\s+%s\b" % re.escape(owner), text, re.M)


def verdict(row):
    """PUBLIC or PRIVATE where the signals decide it alone, else READ: a person reads the code."""
    if row["publicReturners"] or row["ports"] or (row["module"] and not row["local"]):
        return "PUBLIC"
    named = len(row["namedOnOwningPage"])
    if named >= 2 and named * 2 >= len(row["methods"]):
        return "PUBLIC"
    if not (row["namedOnOwningPage"] or row["ownerNamedOn"]):
        return "PRIVATE"
    return "READ"


def has_comment(lines, line):
    """A comment on the line, or the nearest comment above it in its paragraph (one comment may head a run)."""
    index = line - 1
    if re.search(r"\)\s*--", lines[index]):
        return True
    for above in range(index - 1, -1, -1):
        if not lines[above].strip():
            return False
        if COMMENT.match(lines[above]):
            return True
    return False


def read_pages(root):
    pages = {}
    for page in sorted((root / "docs/reference").rglob("*.md")):
        text = page.read_text(encoding="utf-8")
        covered = [m.group(2) for m in re.finditer(r"<!-- reference: (module|methods) \S+ (\S+)", text)]
        pages[page.relative_to(root).as_posix()] = (text, covered, set(CODE_SPAN.findall(text)))
    return pages


def named_in(spans, owner, method):
    """A code span naming the method: `Owner:Method`, `x:Method (...)`, `.Method`, or the bare name."""
    pattern = re.compile(r"(?:^|[\s.:(])%s(?:\s*\(|$|\s)" % re.escape(method))
    return any(pattern.search(span) for span in spans)


def classify(root):
    sys.path.insert(0, str(root / ".workbench/bin"))
    import reference_source as R
    pages = read_pages(root)
    ports = []
    sources = {}
    for file in sorted(root.glob("lua/**/*.lua")):
        rel = file.relative_to(root).as_posix()
        text = file.read_text(encoding="utf-8")
        source = R.read_lua_source(rel, text)
        sources[rel] = (text, source)
        for line, name, names in read_name_lists(text.splitlines()):
            ports.append(("%s:%d %s" % (rel, line, name), names))
        for declared in source.classes:
            if declared.kind is R.Kind.PORT and declared.listed:
                ports.append(("%s:%d %s" % (rel, declared.line, declared.name), set(declared.listed)))
    rows = []
    for rel, (text, source) in sources.items():
        lines = text.splitlines()
        actions = {c.table: c.registered for c in source.classes if c.kind is R.Kind.ACTION}
        for line in lines:
            made = ACTION_LINE.match(line)
            if made and made.group(1) not in actions:
                actions[made.group(1)] = "(made by %s)" % line.strip()[:60]
        groups = OrderedDict()
        for contract in source.contracts:
            if contract.kind is R.Kind.METHOD and contract.owner not in EXPORT_OWNERS:
                groups.setdefault(contract.owner, []).append(contract)
        for owner, methods in groups.items():
            action = actions.get(owner)
            counted = [m for m in methods if not (action and HOOK.match(m.name.split(".")[-1]))]
            if not counted:
                continue
            names = [m.name.split(".")[-1] for m in counted]
            declared_local = bool(re.search(r"^\s*local\s+%s\b" % re.escape(owner), text, re.M))
            returners, public = set(), set()
            for index, line in enumerate(lines):
                if any(p.search(call_text(lines, index)) for p in constructor_patterns(owner)):
                    found = enclosing_function(lines, index)
                    where = "%s:%d" % (found[0], found[1]) if found else "file:%d" % (index + 1)
                    returners.add(where)
                    # made and handed back on the line itself: a table made and kept inside is not returned
                    if found and found[0].split(".")[0].split(":")[0] != owner and re.search(r"\breturn\b", line) \
                            and is_public_function(lines, found[1], source.module, text):
                        public.add(where)
            # a port names the table when at least two of its methods, and at least half, are the port's
            port_hits = sorted(((len(set(names) & listed), where) for where, listed in ports
                                if len(set(names) & listed) >= 2 and len(set(names) & listed) * 2 >= len(names)),
                               reverse=True)
            owning = [p for p, (_, covered, _) in pages.items() if any(rel.startswith(c.rstrip("/")) for c in covered)]
            on_owning = sorted({n for n in names for p in owning if named_in(pages[p][2], owner, n)})
            owner_spans = sorted(p for p, (_, _, spans) in pages.items()
                                 if any(re.search(r"(?:^|\W)%s(?:[.:]\w|\s*$)" % re.escape(owner), s) for s in spans))
            rows.append({
                "file": rel, "line": counted[0].line, "owner": owner, "module": source.module,
                "action": action or "", "local": declared_local, "methods": names,
                "commented": sum(has_comment(lines, m.line) for m in counted),
                "uncommented": [m.name.split(".")[-1] for m in counted if not has_comment(lines, m.line)],
                "returners": sorted(returners), "publicReturners": sorted(public), "ports": [w for _, w in port_hits],
                "owningPages": owning, "namedOnOwningPage": on_owning, "ownerNamedOn": owner_spans,
            })
    # A table returned by a method of a public table is public too (nav_notes' Note, by Set:Drop).
    changed = True
    while changed:
        changed = False
        public_tables = {(r["file"], r["owner"]) for r in rows if verdict(r) == "PUBLIC"}
        for r in rows:
            for where in r["returners"]:
                owner = re.split(r"[.:]", where)[0]
                if owner != r["owner"] and (r["file"], owner) in public_tables and where not in r["publicReturners"]:
                    r["publicReturners"].append(where)
                    changed = True
    for r in rows:
        r["verdict"] = verdict(r)
        reading = READINGS.get((r["file"], r["owner"]))
        r["decided"], r["final"], r["why"] = ("read",) + reading if reading else ("script", r["verdict"], "")
    return rows


def describe(r):
    """How a table is reached, from its signals, as a row says it."""
    if r["why"]:
        return r["why"]
    said = []
    if r["publicReturners"]:
        said.append("returned by " + ", ".join("`%s` (:%s)" % tuple(w.rsplit(":", 1)) for w in r["publicReturners"]))
    if r["ports"]:
        said.append("answers " + ", ".join("`%s`" % w.split(" ")[-1] + " (`%s`)" % w.split(" ")[0] for w in r["ports"][:1]))
    if r["module"] and not r["local"]:
        said.append("a global of `%s`" % r["module"])
    if r["namedOnOwningPage"] and not said:
        said.append("%d of its methods named on `%s`" % (len(r["namedOnOwningPage"]), ", ".join(
            p.replace("docs/reference/", "") for p in r["owningPages"])))
    if not said:
        said.append("no public function returns it, no port names it, no page names it")
    return "; ".join(said)


def markdown(rows):
    out = ["| Table | Kind | How reached | Verdict | By | Methods | Commented | Methods (_italic_: no comment) |",
           "|---|---|---|---|---|---|---|---|"]
    for r in rows:
        names = ", ".join("_%s_" % n if n in r["uncommented"] else n for n in r["methods"])
        kind = "action" if r["action"] else ("global" if not r["local"] else "object")
        out.append("| `%s:%d` `%s` | %s | %s | %s | %s | %d | %d | %s |" % (
            r["file"].replace("lua/", "", 1), r["line"], r["owner"], kind, describe(r), r["final"], r["decided"],
            len(r["methods"]), r["commented"], names))
    return "\n".join(out)


# What reading the code decided where the signals do not, or where they mislead: (file, owner) -> (verdict, why).
READINGS = {
    ("lua/autorun/server/responserules.lua", "Service"): ("PUBLIC",
        "the global `ResponseRules` (`responserules.lua:26-27`), which base_nextbot2 speaks through "
        "(`sv_speech.lua:16`, `:54`); reached by its global name alone, and no page names it"),
    ("lua/entities/base_nextbot2/body/sv_body.lua", "BodyHost"): ("PUBLIC",
        "the `host.body` that `engine.NextBotBody (bot, host)` takes (`engine.md:79`), whose methods the binary "
        "calls by name (`native/src/engine/nextbot_bind.rs:164`, `:190`): the table is base_nextbot2's (handed over at "
        "`sv_body.lua:146-147`), the interface the binary's"),
    ("lua/entities/base_nextbot2/body/sv_body.lua", "BodyState"): ("PRIVATE",
        "kept as `self.state.body` (`init.lua:170`), which no page of base_nextbot2 names; its one method is called "
        "only by `sv_locomotion.lua:722`"),
    ("lua/entities/base_nextbot2/body/sv_body.lua", "Body"): ("PRIVATE",
        "the file's own table, `include`d by `base_nextbot2/init.lua` alone (`Body.Form`, `:170`)"),
    ("lua/entities/base_nextbot2/body/sv_speech.lua", "Speech"): ("PRIVATE",
        "the file's own table, `include`d by `init.lua:31`; `Speech.New` returns a plain table, not `Speech` "
        "(`sv_speech.lua:16`); the page's `New` is another"),
    ("lua/entities/base_nextbot2/locomotion/sv_jumps.lua", "Jumps"): ("PRIVATE",
        "functions of the file, called by `init.lua:177` and `sv_locomotion.lua` (`:162`, `:496`, `:514`); "
        "`Jumps.New` returns a plain table kept as `self.state.jumps`"),
    ("lua/entities/base_nextbot2/locomotion/sv_motion_engine.lua", "Engine"): ("PRIVATE",
        "it answers the `ENGINE` port, but that port is base_nextbot2's own seam for fakes (`sv_motion.lua:30`, "
        "in a file-local `_M` that `sv_locomotion.lua:25` includes), which no page names; the script's port signal "
        "says PUBLIC"),
    ("lua/entities/base_nextbot2/vision/sv_vision.lua", "Attending"): ("PRIVATE",
        "kept as `self.state.attention` (`init.lua:180`) and reached only through `ENT` methods that wrap it "
        "(`sv_vision.lua:309-335`)"),
    ("lua/entities/nextbot_cscanner/behavior.lua", "Scanner"): ("PUBLIC",
        "the `Scanner` action family `nextbot-cscanner.md` names; `Carry` is the step its members share "
        "(`behavior.lua:276`, `:307`, `:343`), called nowhere else"),
    ("lua/includes/modules/nav_notes.lua", "Note"): ("PUBLIC",
        "returned by `set:Drop` (`nav_notes.lua:137-151`), and `nav-notes.md:59` says it has `Remove ()`"),
    ("lua/includes/modules/responserules_script.lua", "Parser"): ("PRIVATE",
        "made inside `Loader:File` (`:314`); `Load` returns the definitions, not the parser (`:328`)"),
    ("lua/includes/modules/responserules_script.lua", "Loader"): ("PRIVATE",
        "made inside `Load` (`:319`), which returns `loader.defs`, not the loader"),
    ("lua/nextbot2/debug/route_record.lua", "graph"): ("PRIVATE",
        "made by the local `Graph` (`:224`) and handed only to `graph.pathfinder` inside `Replay` (`:248`); "
        "it answers foundation's pathfinder graph port, which is foundation's"),
    ("lua/nextbot2/debug/wire.lua", "NbDebug"): ("PUBLIC",
        "the module `nextbot2.debug.wire`, published by hand (`wire.lua:16-17`); reached by its global name "
        "alone, and no page has a section for it"),
    ("lua/nextsoldier/behavior/group_identity.lua", "Order"): ("PUBLIC",
        "`Muster`, `FallBack` and `Assault` (`:825-845`) return instances of its subclasses through `NewOrder` "
        "(`:120`); `behavior.md` names 9 of its methods"),
}

HANDLE = re.compile(r'const\s+NAME\s*:[^=]*=\s*c"([A-Za-z_][\w.]*)"\s*;\s*const\s+METHODS\b')


def list_handles(root):
    """The binary's handles: each `impl Native` naming a NAME and a METHODS table, its methods read by
    reference_source.read_rust_handle (a metamethod is private there and left out)."""
    import reference_source as R
    handles = []
    for file in sorted((root / "native").rglob("*.rs")):
        rel = file.relative_to(root).as_posix()
        if "/target/" in rel:
            continue
        for found in HANDLE.finditer(file.read_text(encoding="utf-8")):
            methods = [c for c in R.read_rust_handle(root, rel, found.group(1))
                       if c.visibility is not R.Visibility.PRIVATE]
            line = file.read_text(encoding="utf-8").count("\n", 0, found.start()) + 1
            handles.append({"file": rel, "line": line, "name": found.group(1), "methods": [c.name for c in methods],
                            "commented": sum(bool(c.description) for c in methods)})
    return handles


def list_ports(root):
    """Every Port.New and every port-like name list in lua/, with whether a caller outside its file can name it: a
    global of a module, rather than a local or a global of an entity's or a file's own table."""
    import reference_source as R
    ports = []
    for file in sorted(root.glob("lua/**/*.lua")):
        rel = file.relative_to(root).as_posix()
        text = file.read_text(encoding="utf-8")
        source = R.read_lua_source(rel, text)
        found = [(c.line, c.name, set(c.listed or ()), "Port.New") for c in source.classes if c.kind is R.Kind.PORT]
        found += [entry + ("list",) for entry in read_name_lists(text.splitlines()) if not entry[1].startswith("[")]
        for line, name, names, kind in found:
            exported = bool(source.module) and not re.search(r"^\s*local\s+%s\b" % re.escape(name), text, re.M)
            ports.append({"file": rel, "line": line, "name": name, "methods": sorted(names), "module": source.module,
                          "exported": exported, "kind": kind})
    return ports


def main(argv):
    parser = argparse.ArgumentParser()
    parser.add_argument("--root", default=str(HERE.parents[2]))
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--handles", action="store_true", help="the binary's handles instead")
    parser.add_argument("--markdown", action="store_true", help="the rows of tables.md, with the readings applied")
    parser.add_argument("--ports", action="store_true", help="the ports and port-like name lists instead")
    options = parser.parse_args(argv)
    root = Path(options.root)
    if options.handles or options.ports:
        sys.path.insert(0, str(root / ".workbench/bin"))
        listed = list_handles(root) if options.handles else list_ports(root)
        for entry in listed:
            print("%s:%d %s | %d methods%s | %s" % (
                entry["file"], entry["line"], entry["name"], len(entry["methods"]),
                ", %d with a /// doc" % entry["commented"] if options.handles else
                ", %s, module %s, exported %s" % (entry["kind"], entry["module"] or "-", entry["exported"]),
                " ".join(entry["methods"])))
        print("total %d, methods %d" % (len(listed), sum(len(e["methods"]) for e in listed)))
        return
    rows = classify(root)
    if options.markdown:
        print(markdown(rows))
        return
    if options.json:
        print(json.dumps(rows, indent=1))
        return
    for r in rows:
        print("%s %s:%d %s%s | %d methods, %d commented | local=%s | returned by %s, public %s | ports %s | pages %s, named there %s | owner named on %s" % (
            r["verdict"], r["file"], r["line"], r["owner"], " (action %s)" % r["action"] if r["action"] else "", len(r["methods"]),
            r["commented"], r["local"], r["returners"] or "-", r["publicReturners"] or "-", r["ports"] or "-", r["owningPages"] or "-",
            r["namedOnOwningPage"] or "-", r["ownerNamedOn"] or "-"))
    print("tables %d, methods %d" % (len(rows), sum(len(r["methods"]) for r in rows)))


if __name__ == "__main__":
    main(sys.argv[1:])
