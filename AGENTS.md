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

## Shared behaviour

[zs-common-rs](https://github.com/Zig-darkS/zs-common-rs) holds what
[Geminika](https://github.com/Zig-darkS/zs-geminika-rs) and
[Sound-Router](https://github.com/Zig-darkS/zs-sr) have in common. When one of
them has to behave the way the other one already does, do not copy the code:
move it into `zs-common`, commit it there, and make both applications use it.
