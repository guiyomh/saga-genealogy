---
paths:
  - "crates/**"
  - "Cargo.toml"
  - "deny.toml"
---

# Rust code

- No `unsafe` in core crates: every core crate starts with `#![forbid(unsafe_code)]`.
- Only `saga-app` may depend on a user interface framework. The core crates stay usable from a command line or a web version.
- Every dependency must have a license compatible with the AGPL v3 and no known vulnerability that reaches Saga; `just licenses` (`cargo deny check`) enforces both. An advisory that does not reach Saga is ignored in `deny.toml`, with the reason.
- Outside tests, no `unwrap()`: what cannot fail says why with `expect`, and what can fail returns its error. Every crate's `lib.rs` and `main.rs` deny `clippy::unwrap_used`. A `Result` is never dropped in silence (`unused_must_use` is denied): `let _ =` says it is left on purpose.
- New crates inherit the workspace package fields and lints (`[lints] workspace = true`).
