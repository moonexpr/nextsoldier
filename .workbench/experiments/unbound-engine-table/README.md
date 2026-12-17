# unbound-engine-table

**Question:** Does the unbound build of `gmsv_nextbot2`, opened under jaycemod's harness with no
`server.so` to bind, publish the whole `nextbot2.engine` table, so that a native-pass Lua test could
compare its names with the reference reader's (T-10 of `docs/api-authoring-plan.md`)?

Status: answered (2026-12-17): no. It publishes one key, `refused` (`"server.so is not loaded"` on
linux64). `gmod13_open` (`native/src/engine/binding.rs`) fills the table, `FUNCTIONS`, the buttons
and every `provide`, only in its `Ok(binding)` arm; the `Err` arm sets `refused` alone. jaycemod's
`tests/nextbot2_native_open_test.lua` already holds this ("a refused engine publishes nothing that
needs the binding"). So T-10's comparison is two `cargo test`s in `engine::binding::tests`:
`test_functions_match_the_reference_reader` (`FUNCTIONS`) and
`test_bound_buttons_match_the_reference_reader` (the bound buttons). Delete the folder once nothing
reads it.

## How to run

Build the workspace (`cargo build --release --workspace` in `native/`), then from jaycemod's root,
with `addons/nextsoldier` linked to this checkout:

    luajit /home/user/nextsoldier/.workbench/experiments/unbound-engine-table/probe.lua

It prints the engine's keys and its refusal; `results/probe.txt` holds the run above.
