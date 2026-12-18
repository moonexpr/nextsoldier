# Rust Project: NextSoldier

## Build & Test Commands
- Build: `cargo build`
- Test: `cargo test`
- Test with output: `cargo test -- --nocapture`
- Lint: `cargo clippy -- -D warnings`
- Format: `cargo fmt`
- Check (fast, no codegen): `cargo check`
- Audit dependencies: `cargo audit`
- Documentation: `cargo doc --open`

## Rust Edition and Toolchain
- Edition: 2021 (always specify in Cargo.toml)
- MSRV: 1.82.0 (stable), set as `rust-version` in `native/Cargo.toml`'s `[workspace.package]`, which each crate takes; no `rust-toolchain.toml` pins a toolchain
- Do NOT use nightly features

## Error Handling
- Libraries: use `thiserror` — derive `Error` for all custom error types
- Applications/binaries: use `anyhow` — propagate with `?`, add context with `.context()`
- Never use `.unwrap()` or `.expect()` in library code
- `.expect()` is acceptable in binary main() for setup failures (file not found, etc.)
- Never use `.unwrap()` in tests — use `?` with `#[tokio::test]` or return `Result<(), Box<dyn Error>>`
- Propagate errors with `?` unless there is a documented reason to handle locally

## Clippy Policy
- Treat all warnings as errors: `cargo clippy -- -D warnings`
- Run clippy before committing, not just before merging
- Do not use `#[allow(clippy::...)]` without a comment explaining why

## Code Style
- All public items (structs, enums, functions, traits, modules) must have doc comments (`///`)
- Private items: doc comments are encouraged but not required
- Prefer explicit type annotations on public function signatures
- Do not use wildcard imports (`use foo::*`) except in test modules

## Dependency Policy
- Prefer minimal dependencies — justify each new crate in the PR description
- Pin exact versions for production binaries (`=1.2.3` in Cargo.toml)
- Use `^` (caret) for library crates (allows compatible updates)
- Run `cargo audit` before every release
- Do not add a crate to solve a problem that can be solved with std in under 20 lines

## Testing
- **Test creation is paused (the PROMPTER, 2026-12-18: "we are also avoiding test creation at the moment because we are revision test policy").** Do not write new tests, and do not add test files, until the PROMPTER says the policy is settled. Existing tests keep running and must keep passing. The conventions below describe how tests are written once creation resumes.
- Unit tests: `#[cfg(test)]` module at the bottom of each file
- Integration tests: `tests/` directory
- Test naming: `test_<function_name>_<scenario>` pattern
- Use `cargo test -- --nocapture` when debugging output
- Mock external dependencies using trait objects, not concrete types
- Aim for 80%+ coverage on library crates; focus on edge cases not happy paths

## Memory Safety and Unsafe
- No `unsafe` blocks without a `// SAFETY:` comment explaining the invariants upheld
- If `unsafe` is required, isolate it in a dedicated module (e.g., `src/ffi/` or `src/sys/`)
- Prefer `Arc<Mutex<T>>` over raw pointers for shared state across threads
- Do not use `Rc<RefCell<T>>` in async code (not `Send`)
- If you need `unsafe`, ask before writing it — we may have a safe alternative

## Module Structure
- `src/lib.rs` or `src/main.rs` — crate root, minimal logic
- `src/error.rs` — all custom error types
- `src/types.rs` — shared types and newtypes
- Keep modules focused: one concern per file, not one per type

## Rules and Descriptions
- A rule is what this file, the PROMPTER's global rules, or the PROMPTER in conversation states. Nothing else is one.
- `docs/`, the README, code comments and commit messages describe how the code works and why it was built that way. Agents wrote most of them. A sentence there such as "the binary writes no shared vtable" is a fact about the code on the day it was written, not a constraint on the next change.
- When a change makes such a sentence false, rewrite the sentence. Do not report the change as breaking a rule, do not put "this departs from the documented rule" in a question, a plan, a PR or a summary, and do not ask permission on that ground.
- Before calling anything a rule, quote the line where the PROMPTER set it. If there is none, call it a description.
- A design's real costs are still worth naming, on their merits: "a patched shared vtable reaches every caller and must be restored at unload" is a cost; "the docs say we never do that" is not an argument.

## Git Workflow
- **Merge straight into `indev`; open no pull request (the PROMPTER, 2026-12-18: "merge directly with indev no pr needed").** When work is done and its checks pass, merge it into `indev` and push `indev`. Do not create a PR and do not target `main`. Do not force-push `indev`; if the push is rejected, fetch, merge `origin/indev` into the work, and push again.
