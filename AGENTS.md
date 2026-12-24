# AGENTS.md

Rules for AI agents and humans working in this repository.

- `zs-common` holds code used by more than one Zig-darkS application. Nothing
  specific to one application belongs here.
- English only in code, comments, documentation and commit messages.
- Every module compiles on Linux and Windows; Windows-only features are stubbed
  elsewhere.
- `unsafe` needs a `SAFETY` comment and a narrowly scoped `#[allow(unsafe_code)]`.
- Before committing: `cargo fmt`, `cargo clippy --all-features --all-targets -- -D warnings`,
  `cargo test --all-features`. CI repeats them on Windows.
- Applications depend on this crate by git revision, so a change reaches them
  only when they update it.
