# api-tables

**Question:** Which tables in `lua/` that carry methods and are no export are public (a public function
returns them, a port names them, a page of `docs/reference` reaches them) and which are private, and
how many methods does each side hold (T-09 of `docs/api-authoring-plan.md`)?

Status: answered at e333ef6 (2026-12-17). The findings are
`.workbench/artifacts/api-plan/tables.md`, whose rows `classify.py --markdown` prints. Delete the folder
once the architect has approved the list and D4's count is fixed.

## How to run

From anywhere; it reads the repository it is in (`--root` for another) through
`.workbench/bin/reference_source.py` and writes nothing but standard output:

    python3 classify.py               # one line a table: its signals and the script's verdict (READ: undecided)
    python3 classify.py --json        # the same, as data
    python3 classify.py --markdown    # tables.md's rows, the readings applied (READINGS in the script)
    python3 classify.py --ports       # every Port.New and port-like name list, with whether a module exports it
    python3 classify.py --handles     # the binary's handles: NAME and METHODS of each impl Native in native/

## What it measures, and its limits

- A public returner is a function whose `return` line makes the table, found by pattern
  (`setmetatable`, `New`, a maker named `New...`), followed one step through tables already public.
  A table made in one function and returned by another is missed; those were read.
- A port match needs two of the table's methods and half of them in one list; a capitalised constant
  holding method names counts as a list, which also catches lists that are no port (`EVENTS`,
  `NETWORKED`): `--ports` shows them, and tables.md names the three that are ports.
- The page signal matches method names in code spans of the pages covering the file, so a common
  name can match another table's entry.
- `READINGS` holds what reading the code decided, each with its evidence by file and line.
