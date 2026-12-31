---
name: port-unit
description: Port a Gramps 6.0.8 unit from upstream/ to Rust 1:1 with its tests, deviations, and ledger update. Use when porting, finishing, or verifying a Gramps unit tracked in port/ledger/units/.
---

# Port a Gramps unit

Follow the rules in `AGENTS.md` and `.claude/rules/` (`porting.md`, `ledger.md`, `architecture.md`, `rust.md`, `data.md`, `writing.md`). Never modify `upstream/`.

## Steps

1. Find the unit's line in `port/ledger/units/` and read the Gramps module and its tests in `upstream/`.
2. Check `docs/architecture.md` and existing crates before adding a module, crate, or dependency between crates (ask the user before adding a dependency between two crates).
3. Port the module 1:1 to Rust with a header comment naming the Gramps file (for example `//! Port of gramps/gen/lib/date.py`), and port its test cases under their Gramps names. Keep core crates `#![forbid(unsafe_code)]` and free of UI frameworks. Use only Gramps or synthetic test fixtures.
4. Record every deviation from Gramps in `port/notes.md` under the unit's milestone. If Gramps loses, exposes, or misreads data, tell the user and propose the fix as a recorded deviation.
5. Update the unit's line in `port/ledger/units/` in the same change: status (`verified` only if the proof test exists and passes), deviations pointing to `port/notes.md`, and the most precise passing test as proof. Never mark a unit `removed` without a user decision in `port/notes.md`.
6. If the set of tracked Gramps units changed, run `just ledger-gen` then `just ledger-check`.
7. Run targeted tests while iterating (`cargo test -p <crate> --test <name>`), then go on with the screens, the review, the one `just check` and the pull request, as in steps 5 to 7 of the `production-flow` skill.
