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
- An error is returned by the function that meets it, never kept aside to come out later: no field that remembers a failure for the next call. The one exception is `DbGeneric`'s reads without an error to return (`port/notes.md`, M9), which the window shows at once; do not add to it.
- An error has a type. A function does not return `Result<_, String>`: it returns the error of its crate, an `enum` when the caller can do different things about the cases, with `Display`, `std::error::Error` and a `From` for each error it wraps, so that the caller writes `?` and not `map_err(|e| e.to_string())`. `just errors-check` enforces the first part. Where Saga follows a Python exception of Gramps, its text is a `saga_calc::pyconv::PyException`. The text becomes a sentence only at the edge: `saga_app::failure::Failure` in the window, the exit code and the standard error in `saga-cli`.
- What must be released is released by `Drop`: a transaction left open takes itself back (`DbGeneric::with_txn`, `Transaction`), a tree dropped is closed and gives its lock back. Never rely on a call that every error path must remember.
- A function borrows what it does not keep (`&mut DbGeneric`), and does not take a value to give it back at the end: an early return would lose it.
- A closed set of values is an `enum`, not a string or a number compared in several places; texts and numbers are read into it once, at the edge (file, preference, command line).
- A helper exists once, in the lowest crate that can hold it. Python's `int()` and `str.strip()` are `saga_i18n::pystr`; a crate that needs another error wraps that function, it does not write the parsing again.
- A source has one subject and at most 1,500 lines, 1,000 in `saga-app`; past that, cut it by subject into modules of a folder. `just size-check` enforces it: the files that were longer are listed in `port/tools/size-known.txt` and do not grow, so what is added to them goes in a module of its own.
- Code that Saga adds to Gramps (a screen, a tool, a report theme, the shared tree) arrives with tests of what it gives, in the same pull request: the values, not only that it runs. The code ported from Gramps has its Gramps tests and its oracle; Saga's own code has no other model than its tests.
- `pub` is for what another crate, or a test of the crate, calls; the rest is `pub(crate)` or `pub(super)`, and a module nobody outside needs is not `pub mod`. The lint `unreachable_pub` of the workspace refuses a `pub` inside a private module.
- New crates inherit the workspace package fields and lints (`[lints] workspace = true`).
