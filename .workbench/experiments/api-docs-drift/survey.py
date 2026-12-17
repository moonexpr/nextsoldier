#!/usr/bin/env python3
"""What reference_check does not see: Rust registrations, free-standing examples, unresolved names, the other copies."""
# Parts, each printed under its own heading (run one with its name, or all with none):
#
#   rust      every name a Rust file gives Lua (set_function, (c"Name", fn) tuples, Act kinds, buttons):
#             where, whether its fn has `///` docs, whether docs/reference has it as an entry or at all
#   blocks    the fenced blocks of docs/reference: quoted from a file, or free-standing
#   names     qualified API names in docs/reference (prose, tables, blocks) that the source does not define
#   tables    table rows on the pages by header: those the check reads (Name) and those it does not
#   objects   member functions the documented files define that are no export: named on a page or nowhere
#   values    constants whose value a page quotes: equal to the source's literal or not
#   copies    README.md, CLAUDE.md, docs/ARCHITECTURE.md and jaycemod's CLAUDE.md index against indev
#   anchors   the README's #Lx-Ly links: whether the lines still hold what the link says
#   lua-docs  annotation conventions in lua/: LuaLS tags, comment forms
#
#   survey.py [PART...] [--root REPO] [--jaycemod PATH]
import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / ".workbench/bin"))
import drift  # noqa: E402
import reference_check as rc  # noqa: E402

CODE_SPAN = re.compile(r"`([^`\n]+)`")
IDENT = re.compile(r"[A-Za-z_]\w*")
QUALIFIED = re.compile(r"\b((?:nextbot2|nextsoldier|action_registry|nav_notes)(?:\.[A-Za-z_]\w*)+)")
ENGINE_SHORT = re.compile(r"(?<![\w.])(engine|kinds)\.([A-Z]\w*)")
METHOD = re.compile(r"\b(ENT|BOT)[:.]([A-Za-z_]\w*)")
SET_FUNCTION = re.compile(r'set_function\(\s*l,\s*c"(\w+)",\s*(\w+)')
TUPLE = re.compile(r'\(\s*c"(\w+)",\s*([\w:]+)\s*,?\s*\)')
ACT_NAME = re.compile(r'const NAME: &\'static CStr = c"(\w+)"')
SETFIELD = re.compile(r'setfield\)?\(\s*(?:l,\s*)?-2,\s*c"(\w+)"')


def rust_files(root):
    return [f for f in sorted((root / "native").rglob("*.rs"))
            if "target" not in f.parts and "layout" not in f.parts[len(root.parts):]]


def fn_docs(lines, name):
    """(line, documented) of `fn name` in a file's lines, or None."""
    pattern = re.compile(r"\bfn\s+%s\s*[(<]" % re.escape(name))
    for index, line in enumerate(lines):
        if pattern.search(line):
            above = index - 1
            while above >= 0 and lines[above].strip().startswith("#["):
                above -= 1
            return index + 1, above >= 0 and lines[above].strip().startswith("///")
    return None


def enclosing(lines, index):
    """The const table or fn a line is in."""
    for above in range(index, -1, -1):
        match = re.match(r"\s*(?:pub(?:\([a-z]+\))?\s+)?(?:unsafe\s+)?(?:extern\s+\"[^\"]+\"\s+)?(const|fn|impl)\s+([\w<>: ]+?)\s*[:({<]", lines[above])
        if match and match.group(1) != "impl":
            owner = ""
            if match.group(2).strip() == "METHODS":
                for higher in range(above, -1, -1):
                    impl = re.match(r"\s*impl\b(.*?)\{?\s*$", lines[higher])
                    if impl:
                        owner = " of" + impl.group(1).rstrip()
                        break
            return "%s %s%s" % (match.group(1), match.group(2).strip(), owner)
    return "?"


def read_rust(root):
    """Every Lua name a Rust file registers: {name, fn, file, line, group, documented, fnLine}."""
    found = []
    texts = {f.relative_to(root).as_posix(): f.read_text(encoding="utf-8") for f in rust_files(root)}
    all_lines = {rel: text.splitlines() for rel, text in texts.items()}

    def locate(rel, function):
        if "::" in function:
            parts = function.split("::")
            function = parts[-1]
            guess = "native/src/%s.rs" % "/".join(p for p in parts[:-1] if p != "crate")
            if guess in all_lines:
                rel = guess
        docs = fn_docs(all_lines[rel], function)
        if docs:
            return rel, docs
        text = texts[rel]
        macro = re.search(r"^(\w+)!\(\s*%s\s*,(.*?)\);" % re.escape(function), text, flags=re.S | re.M)
        if macro:
            line = text.count("\n", 0, macro.start()) + 1
            if '"' in macro.group(2):
                return rel, (line, True)          # the macro takes its doc as a literal
            target = macro.group(2).strip().split("::")[-1]
            for other, lines in all_lines.items():
                docs = fn_docs(lines, target)
                if docs and re.search(r"extern \"C-unwind\" fn %s\b" % re.escape(target), texts[other]):
                    return rel, (line, docs[1])   # forwarded: the target's doc
        for other, lines in all_lines.items():
            docs = fn_docs(lines, function)
            if docs and re.search(r"extern \"C-unwind\" fn %s\b" % re.escape(function), texts[other]):
                return other, docs
        return None

    for rel, text in texts.items():
        lines = all_lines[rel]
        tests = re.search(r"^#\[cfg\(test\)\]\n(?:pub\s+)?mod ", text, flags=re.M)
        body = text[:tests.start()] if tests else text
        for pattern, how in ((SET_FUNCTION, "set_function"), (TUPLE, "tuple")):
            for match in pattern.finditer(body):
                name, function = match.groups()
                index = body.count("\n", 0, match.start())
                where = locate(rel, function)
                if where is None:
                    continue
                found.append({"name": name, "fn": function, "file": rel, "line": index + 1, "how": how,
                              "group": enclosing(lines, index), "fnFile": where[0], "fnLine": where[1][0],
                              "documented": where[1][1]})
        for index, line in enumerate(lines):
            act = ACT_NAME.search(line)
            if act and "nextsoldier" in rel:
                found.append({"name": act.group(1), "fn": "constructor::<B>", "file": rel, "line": index + 1,
                              "how": "act-kind", "group": "nextsoldier.engine kinds", "fnFile": rel, "fnLine": index + 1,
                              "documented": any(l.strip().startswith("///") for l in lines[max(0, index - 6):index])})
    return found


def read_fields(root):
    """Non-function fields set on a table being published (refused and the like)."""
    found = []
    for file in rust_files(root):
        rel = file.relative_to(root).as_posix()
        if not re.search(r"(bind|binding|open|unbound|module)\.rs$", rel):
            continue
        for index, line in enumerate(file.read_text(encoding="utf-8").splitlines()):
            match = SETFIELD.search(line)
            if match and re.search(r"[Rr]efused|^Direct|^[A-Z]", match.group(1)):
                found.append((match.group(1), "%s:%d" % (rel, index + 1)))
    return found


def doc_pages(root):
    return {p.relative_to(root).as_posix(): p.read_text(encoding="utf-8")
            for p in sorted((root / "docs/reference").rglob("*.md"))}


def entries_everywhere(root):
    """Every name any page has as a checked entry, and every identifier in any code span or block."""
    data = json.loads((HERE / "results/drift.json").read_text())
    entered = {r["name"].split(".")[-1] for r in data["records"]}
    words = set()
    for text in doc_pages(root).values():
        for span in CODE_SPAN.findall(text):
            words.update(IDENT.findall(span))
        for block in re.findall(r"```.*?```", text, flags=re.S):
            words.update(IDENT.findall(block))
    return data, entered, words


def part_rust(root, options):
    data, entered, words = entries_everywhere(root)
    registered = read_rust(root)
    table = set(rc.read_rust_exports((root / "native/src/engine/binding.rs").read_text(), "FUNCTIONS").required)
    by_group = defaultdict(list)
    for r in registered:
        by_group[(r["file"], r["group"])].append(r)
    print("group | names | fn documented | undocumented | in docs/reference as a checked entry | named in a code span | named nowhere")
    for (file, group), rows in sorted(by_group.items()):
        print("%s %s | %d | %d | %d | %d | %d | %d" % (
            file, group, len(rows), sum(r["documented"] for r in rows), sum(not r["documented"] for r in rows),
            sum(r["name"] in entered for r in rows), sum(r["name"] in words for r in rows),
            sum(r["name"] not in words for r in rows)))
    print("\nby file: documented / total")
    for file in sorted({r["file"] for r in registered}):
        rows = [r for r in registered if r["file"] == file]
        print("  %s: %d / %d" % (file, sum(r["documented"] for r in rows), len(rows)))
    print("\nundocumented registered fns:")
    for r in registered:
        if not r["documented"]:
            print("  %s -> %s  %s:%d" % (r["name"], r["fn"], r["fnFile"], r["fnLine"]))
    print("\nFUNCTIONS table: %d names" % len(table))
    print("functions put on a published table outside FUNCTIONS (set_function), with where:")
    for r in registered:
        if r["how"] == "set_function" and not r["name"].startswith("__"):
            print("  %s  %s:%d  entry=%s named=%s" % (r["name"], r["file"], r["line"], r["name"] in entered, r["name"] in words))
    buttons = re.findall(r'button\("(\w+)"', (root / "native/src/nb_player/input.rs").read_text())
    names = ["%s%sButton" % (verb, b) for b in buttons for verb in ("Press", "Release")]
    print("button functions (%d, made by name at open): entries %d, named in docs %d" % (
        len(names), sum(n in entered for n in names), sum(n in words for n in names)))
    print("fields set on published tables:")
    for name, where in read_fields(root):
        print("  %s  %s  named=%s" % (name, where, name in words))
    print("\nuserdata/object method names registered in Rust that docs/reference names nowhere:")
    for (file, group), rows in sorted(by_group.items()):
        missing = [r["name"] for r in rows if r["name"] not in words and not r["name"].startswith("__")]
        if missing:
            print("  %s %s (%d of %d): %s" % (file, group, len(missing), len(rows), ", ".join(missing)))


def read_blocks(text):
    """(line, language, quoted file or None, code) for each fenced block."""
    lines = text.splitlines()
    blocks, index, pending = [], 0, None
    while index < len(lines):
        marker = rc.MARKER.match(lines[index])
        if marker:
            w = marker.group(1).split()
            pending = w[1] if w and w[0] == rc.QUOTE and len(w) == 2 else None
        fence = re.match(r"^(\s*)```(\w*)", lines[index])
        if fence:
            end = index + 1
            while end < len(lines) and not rc.FENCE.match(lines[end]):
                end += 1
            blocks.append((index + 1, fence.group(2), pending, "\n".join(lines[index + 1:end])))
            pending = None
            index = end
        elif lines[index].strip() and not marker:
            pending = None
        index += 1
    return blocks


def part_blocks(root, options):
    status = drift.read_status(root)
    rows = Counter()
    per_page = defaultdict(Counter)
    lines = Counter()
    for page, text in doc_pages(root).items():
        for line, language, quoted, code in read_blocks(text):
            key = (status.get(page, "other"), language or "(none)", "quoted" if quoted else "free")
            rows[key] += 1
            lines[key] += len(code.splitlines())
            per_page[page][(language or "(none)", "quoted" if quoted else "free")] += 1
    print("page kind | language | quoted or free | blocks | lines")
    for key in sorted(rows):
        print(" | ".join(key), "|", rows[key], "|", lines[key])
    print("\npages with free-standing lua blocks:")
    for page in sorted(per_page):
        if per_page[page][("lua", "free")]:
            print("  %s: free %d, quoted %d" % (page, per_page[page][("lua", "free")], per_page[page][("lua", "quoted")]))


def universe(root):
    """Qualified names the source defines: module.Name, the modules, the Rust tables' names."""
    qualified, modules, shorts, members = set(), set(), set(), set()
    for folder in ("lua", "examples"):
        for file in sorted((root / folder).rglob("*.lua")):
            text = file.read_text(encoding="utf-8", errors="replace")
            for d in drift.read_definitions(file.relative_to(root).as_posix(), text, None):
                short = d["name"].split(".")[-1]
                if folder == "lua":
                    shorts.add(short)
                if d["module"] and d["required"] and folder == "lua":
                    qualified.add("%s.%s" % (d["module"], d["name"]))
                    modules.add(d["module"])
                elif folder == "lua":
                    members.add(d["name"])
    rust = read_rust(root)
    for r in rust:
        shorts.add(r["name"])
    return qualified, modules, shorts, members, rust


def required_exports(root):
    """What reference_check holds a page to: (qualified name, short)."""
    data = json.loads((HERE / "results/drift.json").read_text())
    out = set()
    for r in data["records"]:
        if r["sectionKind"] in ("module", "methods") and r.get("srcRequired"):
            out.add((r.get("section", "").split()[0] + "." + r["name"], r["name"].split(".")[-1]))
        elif r["sectionKind"] in ("rust", "console"):
            out.add((r["sectionKind"] + "." + r["name"], r["name"]))
    return out


def source_words(root):
    words = set()
    for folder, suffix in (("lua", "*.lua"), ("native", "*.rs"), ("examples", "*.lua"), ("scripts", "*")):
        for file in (root / folder).rglob(suffix):
            if file.is_file() and "target" not in file.parts:
                words.update(IDENT.findall(file.read_text(encoding="utf-8", errors="replace")))
    return words


def resolve(name, qualified, modules, rust_names):
    """Whether a dotted name is a module, an export, an export's field, or an engine function."""
    parts = name.split(".")
    for cut in range(len(parts), 0, -1):
        head = ".".join(parts[:cut])
        if head in modules or head in qualified:
            if cut == len(parts):
                return True
            return ".".join(parts[:cut + 1]) in qualified or head in qualified
    if parts[0] in ("nextbot2", "nextsoldier") and len(parts) >= 2 and parts[1] == "engine":
        return len(parts) == 2 or parts[2] in rust_names
    if any(m.startswith(name + ".") for m in modules):
        return True
    return False


def names_in(text):
    """Qualified names, engine.X short forms, and ENT/BOT methods in the code spans and blocks of a text."""
    spans = CODE_SPAN.findall(re.sub(r"```.*?```", " ", text, flags=re.S)) + re.findall(r"```.*?```", text, flags=re.S)
    qualified, engine, methods, bare = set(), set(), set(), set()
    for span in spans:
        qualified.update(QUALIFIED.findall(span))
        engine.update(m[1] for m in ENGINE_SHORT.findall(span))
        methods.update(m[1] for m in METHOD.findall(span))
        for word in IDENT.findall(span):
            if re.match(r"^[A-Z][a-z]+[A-Za-z0-9]*$", word) or re.match(r"^[A-Z][A-Z0-9_]{2,}$", word):
                bare.add(word)
    return qualified, engine, methods, bare


def part_names(root, options):
    qualified, modules, shorts, members, rust = universe(root)
    rust_names = {r["name"] for r in rust} | {n for n, _ in read_fields(root)}
    buttons = re.findall(r'button\("(\w+)"', (root / "native/src/nb_player/input.rs").read_text())
    rust_names |= {"%s%sButton" % (v, b) for b in buttons for v in ("Press", "Release")}
    total, unresolved = 0, []
    for page, text in doc_pages(root).items():
        for number, line in enumerate(text.splitlines(), 1):
            for name in QUALIFIED.findall(line):
                total += 1
                if not resolve(name, qualified, modules, rust_names):
                    unresolved.append((page, number, name))
            for _, short in ENGINE_SHORT.findall(line):
                total += 1
                if short not in rust_names:
                    unresolved.append((page, number, "engine." + short))
    print("qualified names used on the pages (occurrences): %d; not defined by the source: %d (%d distinct)" % (
        total, len(unresolved), len({u[2] for u in unresolved})))
    for name, count in Counter(u[2] for u in unresolved).most_common():
        where = next("%s:%d" % (u[0], u[1]) for u in unresolved if u[2] == name)
        print("  %s  x%d  first %s" % (name, count, where))


def part_tables(root, options):
    status = drift.read_status(root)
    counts = defaultdict(Counter)
    for page, text in doc_pages(root).items():
        header, in_section = None, False
        lines = text.splitlines()
        section = "none"
        for index, line in enumerate(lines):
            marker = rc.MARKER.match(line)
            if marker:
                w = marker.group(1).split()
                if w and w[0] != rc.QUOTE:
                    section = w[0]
            if line.startswith("|"):
                if header is None:
                    header = re.split(r"\s*\|\s*", line.strip().strip("|"))[0].strip() or "(blank)"
                    continue
                if re.match(r"^\|[\s:|-]+\|$", line):
                    continue
                first = line.strip().strip("|").split("|")[0]
                coded = "`" in first
                counts[(status.get(page, "other"), header if header in ("Name", "Function", "Method", "Parameter", "Service", "Method of the set", "Method of the runs") else "(other)",
                        "checked" if section != "none" and header == "Name" else "unchecked")][("rows", coded)] += 1
            else:
                header = None
    print("page kind | table's first header | read by the check | rows with a code span first | other rows")
    for key in sorted(counts):
        print(" | ".join(key), "|", counts[key][("rows", True)], "|", counts[key][("rows", False)])


def part_objects(root, options):
    data, entered, words = entries_everywhere(root)
    objects = data["objects"]
    seen, unique = set(), []
    for o in objects:
        key = (o["file"], o["line"])
        if key not in seen:
            seen.add(key)
            unique.append(o)
    by_owner = defaultdict(list)
    for o in unique:
        by_owner[(o["file"], o["name"].split(".")[0])].append(o)
    print("member functions in documented source files that are no required export: %d (unique by file:line)" % len(unique))
    print("  with a checked entry: %d; named in some code span or block: %d; named nowhere in docs/reference: %d" % (
        sum(o["entered"] for o in unique),
        sum(o["name"].split(".")[-1] in words for o in unique),
        sum(o["name"].split(".")[-1] not in words for o in unique)))
    print("  with a source comment: %d; without: %d" % (sum(bool(o["comment"]) for o in unique), sum(not o["comment"] for o in unique)))
    print("\nfile | owner | methods | with comment | named in docs | first line")
    for (file, owner), rows in sorted(by_owner.items(), key=lambda kv: -len(kv[1])):
        print("%s | %s | %d | %d | %d | %d" % (file, owner, len(rows), sum(bool(o["comment"]) for o in rows),
                                              sum(o["name"].split(".")[-1] in words for o in rows), rows[0]["line"]))


def part_values(root, options):
    data = json.loads((HERE / "results/drift.json").read_text())
    literal = re.compile(r"`(-?\d+(?:\.\d+)?|\"[^\"`]*\"|true|false)`")
    quoted = same = differs = unquoted = 0
    no_literal = 0
    bad = []
    for r in data["records"]:
        if r["sectionKind"] not in ("module", "methods") or r.get("srcFunction") or "srcValue" not in r:
            continue
        if not r["srcValue"]:
            no_literal += 1
            continue
        found = literal.findall(r["description"])
        if not found:
            unquoted += 1
            continue
        quoted += 1
        if r["srcValue"] in found or r["srcValue"].strip('"') in [f.strip('"') for f in found]:
            same += 1
        else:
            differs += 1
            bad.append(r)
    print("constant/field entries whose source is one plain literal: %d" % (quoted + unquoted))
    print("  page quotes a literal: %d (equal to the source %d, different %d); page quotes none: %d" % (quoted, same, differs, unquoted))
    print("constant/field entries whose source value is not a plain literal (table, expression, call): %d" % no_literal)
    for r in bad:
        print("  %s:%d %s page=%s source=%s (%s)" % (r["page"], r["line"], r["code"], literal.findall(r["description"]), r["srcValue"], r["src"]))


def part_copies(root, options):
    qualified, modules, shorts, members, rust = universe(root)
    rust_names = {r["name"] for r in rust} | {n for n, _ in read_fields(root)}
    buttons = re.findall(r'button\("(\w+)"', (root / "native/src/nb_player/input.rs").read_text())
    rust_names |= {"%s%sButton" % (v, b) for b in buttons for v in ("Press", "Release")}
    words = source_words(root)
    exports = required_exports(root)
    export_shorts = {short for _, short in exports}
    jaycemod = options.jaycemod / "CLAUDE.md"
    jtext = jaycemod.read_text(encoding="utf-8")
    start = jtext.index("## nextbot2 and nextsoldier index")
    end = jtext.index("## navgenplus index")
    copies = [
        ("README.md", (root / "README.md").read_text()),
        ("README.md 'Using it'", (root / "README.md").read_text().split("## Using it")[1].split("## Building and testing")[0]),
        ("CLAUDE.md", (root / "CLAUDE.md").read_text()),
        ("docs/ARCHITECTURE.md", (root / "docs/ARCHITECTURE.md").read_text()),
        ("jaycemod CLAUDE.md index", jtext[start:end]),
        ("jaycemod CLAUDE.md whole", jtext),
        ("docs/reference (all pages)", "\n".join(doc_pages(root).values())),
    ]
    print("exports reference_check requires on indev: %d (%d distinct short names)" % (len(exports), len(export_shorts)))
    print("copy | lines | qualified names | of them undefined on indev | engine.X names | undefined | ENT/BOT methods | "
          "CamelCase/CONSTANT words in code | of them export names | of them nowhere in indev source | indev export names it never mentions")
    detail = {}
    for label, text in copies:
        q, e, m, bare = names_in(text)
        q_bad = sorted(n for n in q if not resolve(n, qualified, modules, rust_names))
        e_bad = sorted(n for n in e if n not in rust_names)
        text_words = set(IDENT.findall(text))
        gone = sorted(w for w in bare if w not in words)
        m_bad = sorted(n for n in m if n not in words)
        print("%s | %d | %d | %d | %d | %d | %d (%d gone) | %d | %d | %d | %d" % (
            label, len(text.splitlines()), len(q), len(q_bad), len(e), len(e_bad), len(m), len(m_bad), len(bare),
            len(bare & export_shorts), len(gone), len(export_shorts - text_words)))
        detail[label] = (q_bad, e_bad, m_bad, gone)
    for label, (q_bad, e_bad, m_bad, gone) in detail.items():
        print("\n%s\n  qualified, undefined: %s\n  engine.X, undefined: %s\n  ENT/BOT methods nowhere in source: %s\n  code words nowhere in indev lua/native/examples/scripts (%d): %s" % (
            label, ", ".join(q_bad) or "-", ", ".join(e_bad) or "-", ", ".join(m_bad) or "-", len(gone), ", ".join(gone[:60])))


def part_anchors(root, options):
    text = (root / "README.md").read_text()
    link = re.compile(r"\[([^\]]*)\]\(([^)#\s]+)#L(\d+)(?:-L(\d+))?\)")
    rows = []
    for number, line in enumerate(text.splitlines(), 1):
        for label, path, first, last in link.findall(line):
            first, last = int(first), int(last or first)
            if path.startswith("http"):
                rows.append((number, label, path[-40:], first, last, "external", ""))
                continue
            file = root / path
            if not file.is_file():
                rows.append((number, label, path, first, last, "NO FILE", ""))
                continue
            lines = file.read_text(encoding="utf-8", errors="replace").splitlines()
            state = "past the end (%d lines)" % len(lines) if last > len(lines) else "in range"
            excerpt = " / ".join(l.strip()[:70] for l in lines[first - 1:first + 1])
            rows.append((number, label, path, first, last, state, excerpt))
    print("README line | link text | file | lines | state | the first two lines there now")
    for row in rows:
        print("%d | %s | %s | %d-%d | %s | %s" % row)
    print("anchors: %d" % len(rows))


def part_lua_docs(root, options):
    tags = Counter()
    files = sorted((root / "lua").rglob("*.lua")) + sorted((root / "examples").rglob("*.lua"))
    triple = block = line_comments = 0
    for file in files:
        text = file.read_text(encoding="utf-8", errors="replace")
        tags.update(re.findall(r"---\s*@(\w+)", text))
        triple += len(re.findall(r"^\s*---(?!-)", text, flags=re.M))
        block += len(re.findall(r"--\[\[", text))
        line_comments += len(re.findall(r"^\s*--(?!-|\[\[)", text, flags=re.M))
    print("lua files: %d; LuaLS/EmmyLua tags: %s; `---` lines: %d; `--[[` blocks: %d; `--` comment lines: %d" % (
        len(files), dict(tags) or 0, triple, block, line_comments))
    data = json.loads((HERE / "results/drift.json").read_text())
    lua = [r for r in data["records"] if r["sectionKind"] in ("module", "methods") and "srcForm" in r]
    functions = [r for r in lua if r["srcFunction"]]
    print("documented exports: %d (functions %d, fields/constants %d)" % (len(lua), len(functions), len(lua) - len(functions)))
    print("  comment form, functions:", dict(Counter(r["srcForm"] for r in functions)))
    print("  comment form, fields/constants:", dict(Counter(r["srcForm"] for r in lua if not r["srcFunction"])))
    commented = [r for r in functions if r["srcComment"]]
    print("  function comments that say 'Returns'/'->'/'→': %d of %d; that name every parameter: %d of %d" % (
        sum(bool(re.search(r"[Rr]eturns?\b|->|→", r["srcComment"])) for r in commented), len(commented),
        sum(all(re.search(r"\b%s\b" % re.escape(p), r["srcComment"]) for p in (drift.params_of(r["srcSignature"]) or []) if p != "...")
            for r in commented if drift.params_of(r["srcSignature"])), sum(bool(drift.params_of(r["srcSignature"])) for r in commented)))
    headers = 0
    api_lines = 0
    for file in sorted((root / "lua").rglob("*.lua")):
        head = drift.header_block(file.read_text(encoding="utf-8", errors="replace").splitlines())
        if head:
            headers += 1
            api_lines += len(re.findall(r"^\s{2,}[\w.:]+\s*[({]", head, flags=re.M))
    print("lua/ files opening with a header comment: %d; header lines shaped like an API listing (indented `Name(`): %d" % (headers, api_lines))




def part_gone(root, options):
    """Each copy's code words that indev's source has nowhere: whether git history ever had them in lua/ or native/
    (a name that was the API and is gone) or never (another repo's or the SDK's name), and whether jaycemod's pin has them."""
    import subprocess
    words = source_words(root)
    jtext = (options.jaycemod / "CLAUDE.md").read_text(encoding="utf-8")
    index = jtext[jtext.index("## nextbot2 and nextsoldier index"):jtext.index("## navgenplus index")]
    copies = [("README.md", (root / "README.md").read_text()), ("CLAUDE.md", (root / "CLAUDE.md").read_text()),
              ("docs/ARCHITECTURE.md", (root / "docs/ARCHITECTURE.md").read_text()), ("jaycemod CLAUDE.md index", index),
              ("docs/reference", "\n".join(doc_pages(root).values()))]
    pin = options.pin

    def git(*args):
        return subprocess.run(["git", "-C", str(root)] + list(args), capture_output=True, text=True).stdout

    for label, text in copies:
        bare = names_in(text)[3]
        gone = sorted(w for w in bare if w not in words)
        ever, at_pin, never = [], [], []
        for word in gone:
            if git("grep", "-l", "-w", word, pin, "--", "lua", "native").strip():
                at_pin.append(word)
            elif git("log", "--all", "--oneline", "-1", "-S" + word, "--", "lua", "native").strip():
                ever.append(word)
            else:
                never.append(word)
        print("%s: code words not in indev source %d; in the source at %s: %d; earlier in history only: %d; never in lua/ or native/: %d" % (
            label, len(gone), pin, len(at_pin), len(ever), len(never)))
        print("   at the pin, gone on indev: %s" % (", ".join(at_pin) or "-"))
        print("   in history before the pin only: %s" % (", ".join(ever) or "-"))




def part_rustsig(root, options):
    """nextbot2.engine's entries against the `///` doc of the Rust fn each name is registered with."""
    data = json.loads((HERE / "results/drift.json").read_text())
    registered = {r["name"]: r for r in read_rust(root) if r["group"] == "const FUNCTIONS"}
    texts = {}
    shape = Counter()
    sig = Counter()
    classes = Counter()
    rows = []
    for record in data["records"]:
        if record["sectionKind"] != "rust":
            continue
        r = registered.get(record["name"])
        if r is None:
            shape["no fn found"] += 1
            continue
        lines = texts.setdefault(r["fnFile"], (root / r["fnFile"]).read_text().splitlines())
        index = r["fnLine"] - 2
        doc = []
        while index >= 0 and (lines[index].strip().startswith("///") or lines[index].strip().startswith("#[")):
            if lines[index].strip().startswith("///"):
                doc.append(lines[index].strip()[3:].strip())
            index -= 1
        doc = " ".join(reversed(doc))
        opening = re.match(r"`?(?:engine|nextbot2\.engine)\.%s\s*(\([^)]*\))" % re.escape(record["name"]), doc)
        shape["doc opens with engine.Name(args)" if opening else ("doc, other shape" if doc else "no doc")] += 1
        if opening:
            page, source = drift.params_of(record["code"]), drift.params_of(opening.group(1))
            verdict = "same" if page == source else ("count differs" if len(page or []) != len(source) else "names differ")
            sig[verdict] += 1
            if verdict != "same":
                rows.append("  %s:%d `%s`  vs  %s:%d %s%s" % (record["page"], record["line"], record["code"], r["fnFile"], r["fnLine"],
                                                              record["name"], opening.group(1)))
        ratio, contained = drift.similarity(record["description"], doc)
        classes["copy" if ratio >= 0.85 else "near-copy" if contained >= 0.6 or ratio >= 0.6 else "reworded" if contained >= 0.3 else "unrelated"] += 1
    print("engine entries: %d; doc shape: %s" % (sum(shape.values()), dict(shape)))
    print("parameter lists, page vs the Rust doc's own signature: %s" % dict(sig))
    print("\n".join(rows))
    print("description vs Rust doc: %s" % dict(classes))


PARTS = {"rust": part_rust, "blocks": part_blocks, "names": part_names, "tables": part_tables, "objects": part_objects,
         "values": part_values, "copies": part_copies, "anchors": part_anchors, "lua-docs": part_lua_docs,
         "gone": part_gone, "rustsig": part_rustsig}


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("parts", nargs="*", choices=list(PARTS) + [[]])
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--jaycemod", type=Path, default=Path("/home/user/jaycemod"))
    parser.add_argument("--pin", default="a8ba0d8", help="the commit jaycemod pins addons/nextsoldier at")
    options = parser.parse_args(argv)
    for name in options.parts or PARTS:
        print("\n==== %s ====" % name)
        PARTS[name](options.root, options)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
