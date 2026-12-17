#!/usr/bin/env python3
"""From drift.json: the cross-tabs, the disagreement candidates, what a full entry adds, and the sizing per page."""
#   detail.py [crosstab|disagree|full|sizing ...]     (drift.py first)
import json
import re
import statistics
import sys
from collections import Counter, defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import drift  # noqa: E402

DATA = json.loads((HERE / "results/drift.json").read_text())
LUA = [r for r in DATA["records"] if r["sectionKind"] in ("module", "methods")]
NUMBER = re.compile(r"(?<![\w.])-?\d+(?:\.\d+)?(?![\w.])")


def crosstab():
    for kind in ("stub", "full"):
        mine = [r for r in LUA if r["pageKind"] == kind]
        table = Counter((r.get("srcForm", "no-definition"), r["class"]) for r in mine)
        classes = ["copy", "near-copy", "reworded", "unrelated", "no-comment"]
        print("\n%s pages, comment form x description class (%d entries)" % (kind, len(mine)))
        print("form | " + " | ".join(classes))
        for form in ("above", "run", "header-adjacent", "none"):
            print(form, "|", " | ".join(str(table[(form, c)]) for c in classes))
        functions = [r for r in mine if r.get("srcFunction")]
        print("functions %d: no comment %d; constants/fields %d: no comment %d" % (
            len(functions), sum(r["class"] == "no-comment" for r in functions),
            len(mine) - len(functions), sum(r["class"] == "no-comment" and not r.get("srcFunction") for r in mine)))
        said = [r for r in mine if "read from its name" in r["description"].lower()]
        print("'read from its name' rows: %d, of which the source has no comment: %d" % (
            len(said), sum(r["class"] == "no-comment" for r in said)))
        soldier = [r for r in mine if r.get("srcComment") and re.search(r"\bsoldiers?\b", r["srcComment"], re.I)
                   and r["page"].startswith("docs/reference/nextbot2/")]
        print("nextbot2 entries whose source comment says 'soldier': %d; whose page description also does: %d" % (
            len(soldier), sum(bool(re.search(r"\bsoldiers?\b", r["description"], re.I)) for r in soldier)))
        engine_names = [r for r in mine if r.get("srcComment") and re.search(r"\b[A-Z]\w+::\w+|\bC[A-Z]\w+\b", r["srcComment"])]
        print("entries whose source comment cites an engine class or function (CFoo, Foo::Bar): %d; whose page keeps one: %d" % (
            len(engine_names), sum(bool(re.search(r"\b[A-Z]\w+::\w+|\bC[A-Z]\w+\b", r["description"])) for r in engine_names)))


def disagree():
    """Rows whose description carries a number or a quoted word the comment and the source line do not."""
    found = []
    for r in LUA:
        if not r.get("srcComment"):
            continue
        page_numbers = set(NUMBER.findall(r["description"]))
        source_numbers = set(NUMBER.findall(r["srcComment"])) | set(NUMBER.findall(r.get("srcValue", ""))) | set(NUMBER.findall(r["code"]))
        extra = page_numbers - source_numbers
        missing = set(NUMBER.findall(r["srcComment"])) - page_numbers
        found.append((len(extra), r, sorted(extra), sorted(missing)))
    numbered = [f for f in found if f[0]]
    print("entries with a source comment: %d; whose page description has a number neither the comment nor the definition line has: %d" % (
        len(found), len(numbered)))
    unrelated = [r for r in LUA if r["class"] == "unrelated"]
    print("entries classed unrelated: %d (run form %d, above form %d)" % (
        len(unrelated), sum(r["srcForm"] == "run" for r in unrelated), sum(r["srcForm"] == "above" for r in unrelated)))
    limit = int(sys.argv[sys.argv.index("--limit") + 1]) if "--limit" in sys.argv else 25
    kind = sys.argv[sys.argv.index("--class") + 1] if "--class" in sys.argv else None
    rows = [r for r in LUA if r["class"] == kind] if kind else [f[1] for f in sorted(numbered, key=lambda f: -f[0])]
    for r in rows[:limit]:
        print("\n%s:%d  `%s`  [%s, %s]  src %s" % (r["page"], r["line"], r["code"], r["class"], r["srcForm"], r["src"]))
        print("   PAGE: %s" % r["description"][:330])
        print("   SRC : %s" % r["srcComment"][:330])


def has(pattern, text):
    return re.search(pattern, text, re.I | re.M) is not None


def full():
    for kind in ("full", "stub"):
        heads = [r for r in LUA if r["pageKind"] == kind and r["form"] == "heading"]
        rows = [r for r in LUA if r["pageKind"] == kind and r["form"] == "row"]
        if not heads:
            continue
        print("\n%s pages: %d heading entries, %d row entries" % (kind, len(heads), len(rows)))
        lines = [len(r["body"].splitlines()) + 1 for r in heads]
        words = [len(drift.words(r["description"])) for r in heads]
        comment = [len(drift.words(r.get("srcComment", ""))) for r in heads]
        print("  heading entry length in lines: mean %.1f, median %d, max %d, total %d" % (
            statistics.mean(lines), statistics.median(lines), max(lines), sum(lines)))
        print("  prose words (code blocks left out): mean %.0f; source comment words: mean %.0f (median %d); entries with no source comment: %d" % (
            statistics.mean(words), statistics.mean(comment), statistics.median(comment), sum(c == 0 for c in comment)))
        print("  have a parameter table: %d; say Returns: %d; have a lua block: %d; all three: %d" % (
            sum(has(r"^\|\s*Parameter", r["body"]) for r in heads), sum(has(r"\*\*Returns?\*\*|^Returns", r["body"]) for r in heads),
            sum("```lua" in r["body"] for r in heads),
            sum(has(r"^\|\s*Parameter", r["body"]) and has(r"\*\*Returns?\*\*|^Returns", r["body"]) and "```lua" in r["body"] for r in heads)))
        functions = [r for r in heads if r.get("srcFunction")]
        with_params = [r for r in functions if drift.params_of(r["srcSignature"])]
        print("  function entries %d, with parameters %d; whose page has a parameter table %d; whose source comment names every parameter %d; whose source comment says what it returns %d" % (
            len(functions), len(with_params), sum(has(r"^\|\s*Parameter", r["body"]) for r in with_params),
            sum(all(re.search(r"\b%s\b" % re.escape(p), r.get("srcComment", "")) for p in drift.params_of(r["srcSignature"]) if p != "...") for r in with_params),
            sum(has(r"returns?\b|->|→", r.get("srcComment", "")) for r in functions)))
        shares = []
        for r in heads:
            mine = drift.words(r["description"])
            theirs = set(drift.words(r.get("srcComment", "")))
            if mine:
                shares.append(sum(1 for w in mine if w in theirs) / len(mine))
        print("  share of an entry's prose words that its source comment also has: mean %.2f, median %.2f" % (
            statistics.mean(shares), statistics.median(shares)))
        types = sum(len(re.findall(r"^\|\s*`[^`]+`\s*\|\s*([A-Za-z][^|]*)\|", r["body"], re.M)) for r in heads if has(r"^\|\s*Parameter", r["body"]))
        print("  parameter rows giving a type: %d (the Lua source declares no types)" % types)
        row_words = [len(drift.words(r["description"])) for r in rows]
        if rows:
            print("  row entries: description words mean %.0f; source comment words mean %.0f" % (
                statistics.mean(row_words), statistics.mean(len(drift.words(r.get("srcComment", ""))) for r in rows)))


def sizing():
    status = DATA["status"]
    per = defaultdict(Counter)
    for r in DATA["records"]:
        c = per[r["page"]]
        c["entries"] += 1
        c[r["form"]] += 1
        if r["sectionKind"] in ("module", "methods"):
            c["lua"] += 1
            if r["class"] in ("no-comment", "no-definition"):
                c["noComment"] += 1
            if r.get("srcFunction"):
                c["functions"] += 1
                if drift.params_of(r["srcSignature"]):
                    c["withParams"] += 1
        if r["form"] == "heading":
            c["headingLines"] += len(r["body"].splitlines()) + 1
    seen = set()
    for o in DATA["objects"]:
        key = (o["page"], o["file"], o["line"])
        if key in seen:
            continue
        seen.add(key)
        per[o["page"]]["objects"] += 1
        if not o["comment"]:
            per[o["page"]]["objectsNoComment"] += 1
    print("kind | page | lines | entries | lua functions (with parameters) | constants/fields | no source comment | member functions of other tables in its sources (no comment) | lines per entry")
    totals = defaultdict(Counter)
    for page in sorted(per, key=lambda p: (status.get(p, "other"), p)):
        c = per[page]
        kind = status.get(page, "other")
        lines = DATA["pageLines"][page]
        print("%s | %s | %d | %d | %d (%d) | %d | %d | %d (%d) | %.1f" % (
            kind, page.replace("docs/reference/", ""), lines, c["entries"], c["functions"], c["withParams"],
            c["lua"] - c["functions"], c["noComment"], c["objects"], c["objectsNoComment"], lines / c["entries"]))
        t = totals[kind]
        t["pages"] += 1
        t["lines"] += lines
        for key in c:
            t[key] += c[key]
    for kind, t in totals.items():
        print("TOTAL %s: pages %d, lines %d, entries %d (headings %d, rows %d), functions %d (with parameters %d), no source comment %d, "
              "other member functions %d (no comment %d), lines per entry %.2f, lines in heading entries %d" % (
                  kind, t["pages"], t["lines"], t["entries"], t["heading"], t["row"], t["functions"], t["withParams"], t["noComment"],
                  t["objects"], t["objectsNoComment"], t["lines"] / t["entries"], t["headingLines"]))


PARTS = {"crosstab": crosstab, "disagree": disagree, "full": full, "sizing": sizing}

if __name__ == "__main__":
    chosen = [a for a in sys.argv[1:] if a in PARTS] or list(PARTS)
    for name in chosen:
        print("\n==== %s ====" % name)
        PARTS[name]()
