# api-docs-drift

**Question:** How much of `docs/reference` repeats text the source already holds, what can drift
between the pages, the source and the other descriptions of the API (README, CLAUDE.md,
ARCHITECTURE.md, jaycemod's CLAUDE.md index) without `reference_check.py` noticing, and how much
is left to write?

Status: answered on indev at b205916 (2026-12-17). The findings are
`.workbench/artifacts/api-plan/docs-state.md`. Nothing reads these scripts; delete the folder
once the plan they fed is settled.

The scripts no longer run on this tree. `drift.py` and `survey.py` read `reference_check.py`'s own
patterns and readers (`MODULE_LINE`, `MEMBER_FUNCTION`, `read_rust_exports (text, table)`), which
`dfbf34c` moved into `reference_source.py` (T-01 of `docs/api-authoring-plan.md`) and which take a
file's name since. To measure again, check out `52f5cd6`, the last commit they run at.

## How to run

All three read the repository they are in (`--root` for another) and write nothing but
`results/` (ignored by git). `drift.py` first: the others read its `results/drift.json`.

    python3 drift.py                 # every entry paired with its source definition; per-page table
    python3 detail.py [crosstab|disagree|full|sizing]
                                     # disagree takes --class unrelated|reworded|... and --limit N
    python3 survey.py [rust|rustsig|blocks|names|tables|objects|values|copies|anchors|lua-docs|gone]
                                     # --jaycemod PATH (default /home/user/jaycemod), --pin COMMIT

## What each measures, and its limits

- `drift.py` reuses `reference_check.py`'s own section reader and comment reader
  (`_read_comment_above`), so "the source comment" was exactly what `--skeleton` printed. Both
  have since left `reference_check.py`.
  Description against comment is a word measure, not a reading: `copy` is a difflib ratio of
  0.85 or more over the content words, `near-copy` 0.6 of the description's words found in the
  comment (or ratio 0.6), `reworded` 0.3, `unrelated` below. Comment form: `above` (a `--` line
  directly above), `run` (the nearest comment above in the paragraph, which may belong to
  another definition), `header-adjacent`, `none`.
- `survey.py rust` finds Lua names by `set_function(l, c"Name", f)` and `(c"Name", f)` tuples,
  resolves `f` across files and through the `body_value!`/`forward!` macros, and calls it
  documented when `///` stands above it. Names made at run time (the button functions) are
  counted from `input.rs`'s `button("Name", ...)` list.
- `survey.py copies` and `gone` count code-span words shaped like API names (CamelCase or
  CONSTANT). That over-counts: placeholders in examples, SDK names and other repositories'
  names are among them. `gone` asks git whether a word was ever in `lua/` or `native/`
  (`git log -S`, a substring search: short words match by accident).
- `survey.py anchors` only says whether a link's lines exist; whether they still hold what the
  link says was judged by reading, in the artifact.
