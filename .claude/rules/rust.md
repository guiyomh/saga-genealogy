---
paths:
  - "crates/**"
  - "Cargo.toml"
  - "deny.toml"
---

# Rust code

- No `unsafe` in core crates: every core crate starts with `#![forbid(unsafe_code)]`.
- Only `saga-app` may depend on a user interface framework. The core crates stay usable from a command line or a web version.
- Every dependency must have a license compatible with the AGPL v3; `just licenses` (`cargo deny check licenses`) enforces it.
- New crates inherit the workspace package fields and lints (`[lints] workspace = true`).
