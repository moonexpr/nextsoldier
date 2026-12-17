#!/usr/bin/env python3
"""How far docs/reference repeats, and has drifted from, the comments and signatures in the source."""
# Reads the pages with reference_check's own section reader, pairs every entry with the
# definition the source has under that name, and counts: where the description came from, how
# near it is to the source comment, whether the signature agrees, and what a page adds.
#
#   drift.py [--root REPO] [--out results/drift.json]
#
# Prints tables; the JSON holds every entry for other scripts and for sampling.
import argparse
import difflib
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / ".workbench/bin"))
import reference_check as rc  # noqa: E402

STOP = set("the a an of to in on its it is as and or for by with that this which each from at be are "
           "not no one own when where whether what how than then into out up so only any all else "
           "returns return given nil true false".split())
WORD = re.compile(r"[A-Za-z_][A-Za-z_0-9]+")
TRAILING = re.compile(r"\s--\s?(.*)$")
LITERAL = re.compile(r"^\s*(-?\d+(?:\.\d+)?|\"[^\"]*\"|true|false)\s*$")


def words(text):
    return [w.lower() for w in WORD.findall(text) if w.lower() not in STOP and len(w) > 2]


def similarity(description, comment):
    """ratio: difflib over normalised text; contained: share of the description's words the comment has."""
    a, b = " ".join(words(description)), " ".join(words(comment))
    if not a or not b:
        return 0.0, 0.0
    ratio = difflib.SequenceMatcher(None, a, b).ratio()
    theirs = set(words(comment))
    mine = words(description)
    return ratio, sum(1 for w in mine if w in theirs) / len(mine)


def header_block(lines):
    """The comment block a file opens with."""
    found = []
    for line in lines:
        match = rc.COMMENT_LINE.match(line)
        if not match:
            if not line.strip() and not found:
                continue
            break
        found.append(match.group(1))
    return "\n".join(found)


def split_values(line):
    """`A, B = 1, 2` -> {A: "1", B: "2"} when every right side is a plain literal."""
    if "=" not in line:
        return {}
    left, right = line.split("=", 1)
    right = TRAILING.sub("", right)
    names = [n.strip() for n in left.split(",")]
    values = [v.strip() for v in right.split(",")]
    if len(names) != len(values) or not all(LITERAL.match(v) for v in values):
        return {}
    return dict(zip(names, values))


def read_definitions(path, text, prefix):
    """reference_check's definitions of one file, each with its line, comment form and literal value."""
    lines = text.splitlines()
    header = header_block(lines)
    header_end = len(header.splitlines())
    out = []
    module = ""
    for index, line in enumerate(lines):
        declared = rc.MODULE_LINE.match(line)
        if declared:
            module = declared.group(1)
            continue
        names, signature, is_function, required = [], None, False, False
        member = rc.MEMBER_FUNCTION.match(line)
        field = rc.MEMBER_ASSIGNMENT.match(line)
        if member:
            indent, owner, sep, name, params = member.groups()
            names = ["%s.%s" % (owner, name)]
            signature, is_function = "%s%s%s %s" % (owner, sep, name, params), True
            required = prefix is not None and owner == prefix and not indent
        elif field:
            names = re.split(r"\s*,\s*", field.group(1))
            required = None  # per name below
        elif prefix is None and module:
            function = rc.GLOBAL_FUNCTION.match(line)
            assigned = rc.GLOBAL_ASSIGNMENT.match(line)
            if function:
                names, signature, is_function, required = [function.group(1)], "%s %s" % function.groups(), True, True
            elif assigned:
                names, required = re.split(r"\s*,\s*", assigned.group(1)), True
        if not names:
            continue
        comment = rc._read_comment_above(lines, index)
        direct = index > 0 and rc.COMMENT_LINE.match(lines[index - 1]) is not None
        if comment and index <= header_end + 2 and not direct:
            form = "header-adjacent"
        elif comment and direct:
            form = "above"
        elif comment:
            form = "run"   # the comment that opens a run of definitions, not directly above
        else:
            form = "none"
        if comment and direct and index - 1 < header_end:
            form = "header-adjacent"
        trailing = TRAILING.search(line)
        values = split_values(line)
        for name in names:
            if not rc._is_public(name):
                continue
            short = name.split(".")[-1]
            in_header = re.search(r"(?<![A-Za-z_])%s(?![A-Za-z_0-9])" % re.escape(short), header) is not None
            out.append({
                "name": name, "signature": signature or name, "function": is_function,
                "aliasOfFunction": (not is_function) and re.search(r"=\s*function\b", line) is not None,
                "required": (name.split(".")[0] == prefix) if required is None else required,
                "comment": comment, "form": form, "trailing": trailing.group(1) if trailing else "",
                "inHeader": in_header, "value": values.get(name, ""),
                "file": path, "line": index + 1, "module": module,
            })
    return out


CODE_SPAN = re.compile(r"`([^`]+)`")


def read_page(page, text):
    """Each section with its entries: code span, description, form (row or heading), body."""
    lines = text.splitlines()
    sections = []
    kind, args, entries = "none", (), []
    in_table, listing = False, False
    fence = False

    def close():
        if kind != "none":
            sections.append({"page": page, "kind": kind, "args": list(args), "entries": entries})

    for number, line in enumerate(lines, 1):
        marker = rc.MARKER.match(line)
        if marker:
            w = marker.group(1).split()
            if w and w[0] == rc.QUOTE:
                continue
            close()
            kind, args, entries = w[0], tuple(w[1:]), []
            continue
        if kind == "none":
            continue
        if line.startswith("|"):
            if not in_table:
                listing = rc.TABLE_OF_NAMES.match(line) is not None
            in_table = True
            found = listing and rc.ROW_ENTRY.match(line)
            form = "row"
        else:
            in_table = False
            found = rc.HEADING_ENTRY.match(line)
            form = "heading"
        if not found:
            continue
        name = rc.parse_entry_name(found.group(1), rc._section_prefix(kind, args))
        if not name:
            continue
        if form == "row":
            cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))]
            description, body = " ".join(cells[1:]), ""
        else:
            level = len(line) - len(line.lstrip("#"))
            end = number
            while end < len(lines):
                nxt = lines[end]
                if rc.MARKER.match(nxt) and rc.MARKER.match(nxt).group(1).split()[:1] != [rc.QUOTE]:
                    break
                if nxt.startswith("#") and (len(nxt) - len(nxt.lstrip("#"))) <= level and not nxt.startswith("#!"):
                    inside = sum(1 for l in lines[number:end] if rc.FENCE.match(l)) % 2
                    if not inside:
                        break
                end += 1
            body = "\n".join(lines[number:end])
            description = re.sub(r"```.*?```", " ", body, flags=re.S)
        entries.append({"name": name, "code": found.group(1), "line": number, "form": form,
                        "description": description, "body": body})
    close()
    return sections


def read_status(root):
    """page path -> full, guide or stub, from status.md's own lists."""
    kinds, current = {}, None
    for line in (root / "docs/reference/status.md").read_text().splitlines():
        if line.startswith("## "):
            current = {"Full": "full", "Guid": "guide", "Stub": "stub"}.get(line[3:7])
        link = re.match(r"\|\s*\[[^\]]*\]\(([^)#]+)\)", line)
        if link and current:
            kinds["docs/reference/" + link.group(1)] = current
    return kinds


def params_of(code):
    """The parameter names of a code span or signature, optional brackets dropped; None for no list."""
    match = re.search(r"\((.*)\)", code)
    if not match:
        return None
    inner = match.group(1).replace("[", "").replace("]", "")
    return [p.strip() for p in inner.split(",") if p.strip()]


def source_definitions(root, section):
    path = section["args"][-1]
    source = root / path
    files = rc._list_lua_files(source)
    prefix = None if section["kind"] == "module" else section["args"][0].split("=")[0]
    found = []
    for file in files:
        found.extend(read_definitions(file.relative_to(root).as_posix(), file.read_text(encoding="utf-8"), prefix))
    return found


def source_name(section, name):
    if section["kind"] == "methods" and "=" in section["args"][0]:
        src, shown = section["args"][0].split("=", 1)
        if name.startswith(shown + "."):
            return src + name[len(shown):]
    return name


def classify(entry, definition):
    description = entry["description"]
    if definition is None:
        return "no-definition"
    if not definition["comment"]:
        return "no-comment"
    ratio, contained = similarity(description, definition["comment"])
    entry["ratio"], entry["contained"] = round(ratio, 3), round(contained, 3)
    if ratio >= 0.85:
        return "copy"
    if contained >= 0.6 or ratio >= 0.6:
        return "near-copy"
    if contained >= 0.3:
        return "reworded"
    return "unrelated"


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--out", type=Path, default=Path(__file__).parent / "results/drift.json")
    options = parser.parse_args(argv)
    root = options.root
    status = read_status(root)
    records, objects = [], []
    page_lines = {}
    for page in sorted((root / "docs/reference").rglob("*.md")):
        rel = page.relative_to(root).as_posix()
        text = page.read_text(encoding="utf-8")
        page_lines[rel] = len(text.splitlines())
        for section in read_page(rel, text):
            if section["kind"] not in ("module", "methods"):
                for entry in section["entries"]:
                    records.append({**entry, "page": rel, "pageKind": status.get(rel, "other"),
                                    "sectionKind": section["kind"], "class": "n/a", "body": entry["body"]})
                continue
            definitions = source_definitions(root, section)
            by_name = defaultdict(list)
            for d in definitions:
                by_name[d["name"]].append(d)
            entered = set()
            for entry in section["entries"]:
                name = source_name(section, entry["name"])
                entered.add(name)
                candidates = sorted(by_name.get(name, []), key=lambda d: (not d["required"], not d["comment"]))
                definition = candidates[0] if candidates else None
                record = {**entry, "page": rel, "pageKind": status.get(rel, "other"),
                          "sectionKind": section["kind"], "section": " ".join(section["args"])}
                record["class"] = classify(record, definition)
                if definition:
                    record.update({"src": "%s:%d" % (definition["file"], definition["line"]),
                                   "srcComment": definition["comment"], "srcForm": definition["form"],
                                   "srcSignature": definition["signature"], "srcFunction": definition["function"],
                                   "srcAlias": definition["aliasOfFunction"], "srcValue": definition["value"],
                                   "srcTrailing": definition["trailing"], "srcInHeader": definition["inHeader"],
                                   "srcRequired": definition["required"], "definitions": len(candidates)})
                    page_params, src_params = params_of(entry["code"]), params_of(definition["signature"])
                    if definition["function"]:
                        if page_params is None:
                            record["signature"] = "page-has-no-parameter-list"
                        elif page_params == src_params:
                            record["signature"] = "same"
                        elif len(page_params) != len(src_params):
                            record["signature"] = "count-differs"
                        else:
                            record["signature"] = "names-differ"
                    else:
                        record["signature"] = "page-has-parameters-source-is-assignment" if page_params is not None else "not-a-function"
                records.append(record)
            # what a section's source has that is not required: methods of objects it returns
            for d in definitions:
                if not d["required"] and d["function"]:
                    objects.append({**d, "page": rel, "pageKind": status.get(rel, "other"),
                                    "entered": d["name"] in entered})
    options.out.parent.mkdir(parents=True, exist_ok=True)
    options.out.write_text(json.dumps({"records": records, "objects": objects, "pageLines": page_lines,
                                       "status": status}, indent=1))

    def table(title, rows, head):
        print("\n## " + title)
        print(" | ".join(head))
        for row in rows:
            print(" | ".join(str(c) for c in row))

    lua = [r for r in records if r["sectionKind"] in ("module", "methods")]
    for kind in ("stub", "full", "other"):
        mine = [r for r in lua if r["pageKind"] == kind]
        if not mine:
            continue
        print("\n# %s pages: %d entries (%d rows, %d headings)" % (
            kind, len(mine), sum(r["form"] == "row" for r in mine), sum(r["form"] == "heading" for r in mine)))
        print("description vs source comment:", dict(Counter(r["class"] for r in mine)))
        print("source comment form:", dict(Counter(r.get("srcForm", "no-definition") for r in mine)))
        none = [r for r in mine if r["class"] == "no-comment"]
        print("of the no-comment ones: named in the file header %d, trailing comment on the line %d, neither %d" % (
            sum(r["srcInHeader"] for r in none), sum(bool(r["srcTrailing"]) for r in none),
            sum(not r["srcInHeader"] and not r["srcTrailing"] for r in none)))
        print("page says 'read from its name' / 'undocumented in the source':",
              sum("read from its name" in r["description"].lower() for r in mine),
              sum("undocumented in the source" in r["description"].lower() for r in mine))
        print("signatures:", dict(Counter(r.get("signature", "no-definition") for r in mine)))
    per_page = defaultdict(Counter)
    for r in records:
        c = per_page[r["page"]]
        c["entries"] += 1
        c[r["form"]] += 1
        if r["class"] in ("no-comment", "no-definition"):
            c["noComment"] += 1
        if r.get("signature") in ("count-differs", "names-differ", "page-has-no-parameter-list",
                                  "page-has-parameters-source-is-assignment"):
            c["sigMismatch"] += 1
    for o in objects:
        per_page[o["page"]]["objectMethods"] += 1
        if not o["entered"]:
            per_page[o["page"]]["objectMethodsNoEntry"] += 1
    rows = []
    for page in sorted(per_page, key=lambda p: (status.get(p, "other"), p)):
        c = per_page[page]
        rows.append((status.get(page, "other"), page.replace("docs/reference/", ""), page_lines[page], c["entries"],
                     c["row"], c["heading"], c["noComment"], c["sigMismatch"], c["objectMethods"], c["objectMethodsNoEntry"]))
    table("per page", rows, ["kind", "page", "lines", "entries", "rows", "headings", "noSrcComment", "sigMismatch",
                             "objMethodsInSource", "objMethodsNoEntry"])
    for kind in ("full", "stub", "other"):
        mine = [r for r in rows if r[0] == kind]
        if mine:
            print("TOTAL %s: pages %d, lines %d, entries %d, rows %d, headings %d, noComment %d, sigMismatch %d, objMethods %d, noEntry %d" % (
                kind, len(mine), *[sum(r[i] for r in mine) for i in range(2, 10)]))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
