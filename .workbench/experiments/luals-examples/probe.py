#!/usr/bin/env python3
"""Runs lua-language-server's --check over the pilot pages' examples and examples/ against the reference's meta, and counts what it reports."""
# The question and the answer are this folder's README.md. Run from anywhere:
#
#   python3 .workbench/experiments/luals-examples/probe.py [--luals PATH]
#
# It writes the meta (reference_tool.py --meta) to results/meta/, a library outside the workspace,
# and a workspace under results/ws/ (the fenced `lua` blocks of the pilot pages a file each, a copy
# of examples/, and seeded.lua, examples with one known fault each), checks the workspace under each
# configuration in CONFIGS, and writes results/summary.txt and a diagnostics file a configuration.
# A configuration's meta is "open" (the module tables as the tool writes them, plain tables) or
# "classed" (each module table declared a `---@class` of its own name, so a name the meta lacks is
# an undefined field).
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PAGES = ("nextbot2/world.md", "nextbot2/behavior.md", "nextbot2/host.md", "nextsoldier/engine.md")
FENCE = re.compile(r"^```lua\s*$(.*?)^```\s*$", re.MULTILINE | re.DOTALL)

# One fault a line, each something the meta's contracts let a checker see; the code each should draw.
SEEDED = [
    ("redundant-parameter", "nextbot2.world.doors.IsFloor ({ x = 1, y = 2, z = 3 }, 4)"),
    ("missing-parameter", "nextbot2.world.portal.Past (1, 2, 3)"),
    ("param-type-mismatch", 'nextbot2.world.doors.IsClosed ("shut")'),
    ("undefined-field", "nextbot2.world.doors.IsFlor ({})"),
    ("undefined-field", "nextbot2.behavior.Responder ():Ask (\"ShouldHurry\")"),
    ("param-type-mismatch", "nextbot2.behavior.battery.New ({}):Level (\"now\")"),
    ("missing-parameter", "nextsoldier.engine.TacticalMonitor ()"),
    ("cast-local-type", "local n = 1 n = nextbot2.world.ClipFor ({})"),
    ("undefined-field", "nextbot2.locomotion.move.Mover (print)"),
]

COMMON = {
    "runtime.version": "LuaJIT",
    "workspace.checkThirdParty": False,
    "diagnostics.libraryFiles": "Disable",
}
QUIET = {"diagnostics.disable": ["undefined-global", "lowercase-global"]}
CONFIGS = {
    # LuaLS as it comes: every GMod global is undefined.
    "bare": ("open", dict(COMMON)),
    # GMod's globals left unjudged, so what remains is the meta's signal.
    "quiet": ("open", dict(COMMON, **QUIET)),
    # The same, the module tables classed.
    "quiet-classed": ("classed", dict(COMMON, **QUIET)),
}
TABLE_LINE = re.compile(r"^([A-Za-z_][\w.]*) = \{\}$", re.MULTILINE)


def extract_blocks(out):
    """Each page's fenced `lua` blocks, a file each, so one block's locals never reach another."""
    written = []
    for page in PAGES:
        text = (ROOT / "docs/reference" / page).read_text(encoding="utf-8")
        for number, block in enumerate(FENCE.findall(text), 1):
            path = out / ("%s-%d.lua" % (page.replace("/", "-")[:-3], number))
            path.write_text(block.lstrip("\n"), encoding="utf-8")
            written.append(path)
    return written


def build_meta(results):
    """The meta as the tool writes it (results/meta/open) and with its module tables classed."""
    open_, classed = results / "meta/open", results / "meta/classed"
    shutil.rmtree(results / "meta", ignore_errors=True)
    subprocess.run([sys.executable, str(ROOT / ".workbench/bin/reference_tool.py"), "--meta", str(open_)],
                   check=True, stdout=subprocess.DEVNULL)
    classed.mkdir(parents=True)
    for path in open_.glob("*.lua"):
        text = TABLE_LINE.sub(lambda m: "---@class %s\n%s" % (m.group(1), m.group(0)), path.read_text(encoding="utf-8"))
        (classed / path.name).write_text(text, encoding="utf-8")


def build_workspace(ws):
    shutil.rmtree(ws, ignore_errors=True)
    (ws / "pilot").mkdir(parents=True)
    blocks = extract_blocks(ws / "pilot")
    shutil.copytree(ROOT / "examples", ws / "examples")
    (ws / "seeded").mkdir()
    (ws / "seeded/seeded.lua").write_text("".join(line + "\n" for _, line in SEEDED), encoding="utf-8")
    return blocks


def run_check(luals, ws, name, meta, config):
    config = dict(config, **{"workspace.library": [str(ws.parent / "meta" / meta)]})
    (ws / ".luarc.json").write_text(json.dumps(config, indent=2), encoding="utf-8")
    out = ws.parent / ("check-%s.json" % name)
    out.unlink(missing_ok=True)
    started = time.monotonic()
    done = subprocess.run([luals, "--check=%s" % ws, "--checklevel=Information", "--check_format=json",
                           "--check_out_path=%s" % out, "--logpath=%s" % (ws.parent / "log")],
                          capture_output=True, text=True)
    seconds = time.monotonic() - started
    found = json.loads(out.read_text(encoding="utf-8")) if out.exists() else {}
    return seconds, done.returncode, found


def summarize(name, seconds, code, found, ws):
    by_group, by_code, seeded = Counter(), Counter(), {}
    for uri, diagnostics in found.items():
        path = Path(uri.replace("file://", ""))
        group = path.relative_to(ws).parts[0] if path.is_relative_to(ws) else "other"
        for diagnostic in diagnostics:
            by_group[group] += 1
            by_code[(group, diagnostic.get("code"))] += 1
            if group == "seeded":
                seeded.setdefault(diagnostic["range"]["start"]["line"], []).append(diagnostic.get("code"))
    lines = ["== %s: %.1f s, exit %d, %d diagnostics" % (name, seconds, code, sum(by_group.values()))]
    lines += ["  %s: %d" % (group, count) for group, count in sorted(by_group.items())]
    lines += ["    %s %s: %d" % (group, code_, count) for (group, code_), count in sorted(by_code.items())]
    caught = 0
    for line, (expected, text) in enumerate(SEEDED):
        got = seeded.get(line, [])
        caught += expected in got
        lines.append("  seeded %d %s: %s -> %s" % (line + 1, "caught" if expected in got else "MISSED", text,
                                                    ", ".join(sorted(set(got))) or "nothing"))
    lines.append("  seeded caught: %d of %d" % (caught, len(SEEDED)))
    return lines, found


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--luals", default=os.environ.get("LUALS") or shutil.which("lua-language-server"))
    options = parser.parse_args(argv)
    if not options.luals:
        parser.error("no lua-language-server: give --luals or put it on the path")
    results = HERE / "results"
    ws = results / "ws"
    build_meta(results)
    blocks = build_workspace(ws)
    version = subprocess.run([options.luals, "--version"], capture_output=True, text=True).stdout.strip()
    report = ["lua-language-server %s; %d pilot blocks; %d files in examples/" % (
        version, len(blocks), len(list((ws / "examples").rglob("*.lua"))))]
    for name, (meta, config) in CONFIGS.items():
        lines, found = summarize(name, *run_check(options.luals, ws, name, meta, config), ws)
        report += lines
        details = [("%s:%d %s %s" % (Path(uri.replace("file://", "")).relative_to(ws), d["range"]["start"]["line"] + 1,
                                    d.get("code"), d["message"].splitlines()[0]))
                   for uri, diagnostics in sorted(found.items()) for d in diagnostics]
        (results / ("diagnostics-%s.txt" % name)).write_text("\n".join(details) + "\n", encoding="utf-8")
    (results / "summary.txt").write_text("\n".join(report) + "\n", encoding="utf-8")
    print("\n".join(report))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
