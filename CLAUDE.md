# Saga Genealogy: rules for contributors and agents

Saga ports Gramps 6.0.8 to Rust, 1:1, and gives it a new user interface. The Gramps Python code in `upstream/gramps/` is the specification: when in doubt about a behaviour, the answer is in Gramps. Framing: `docs/cadrage.md`. Pinned version: `port/upstream.md`.

## Rules

- Never modify `upstream/`. Recreate it with `port/tools/fetch-upstream.sh`.
- Port 1:1. Every Rust module names, in its header comment, the Gramps file it ports (for example `//! Port of gramps/gen/lib/date.py`), and ports that file's test cases under their Gramps names.
- Every deviation from Gramps is either a decision recorded in `port/notes.md` with its reason, or a ledger line that is not `verified`. An unrecorded deviation is a bug.
- The ledger (`port/ledger.md` and `port/ledger/units/`) is the only source of truth for progress. Update the unit's line in the same change as the code. A unit is `verified` only if the test named in its proof column exists and passes.
- No fix without a test that fails without it.
- No `unsafe` in core crates: every core crate starts with `#![forbid(unsafe_code)]`. Only `saga-app` may depend on a user interface framework.
- No personal data and no real family tree in the repository. Real trees go in `private/`, which git ignores. Test fixtures come from Gramps or are synthetic.
- Every dependency must have a license compatible with the AGPL v3; `cargo deny check licenses` enforces it.
- Code, comments, test names, commit messages and documentation are in English. `docs/cadrage.md` stays in French.
- Markdown: one paragraph per line, no hard wrapping.
- Documents cite code by path and symbol (`gramps/gen/lib/date.py`, `Date.set_yr_mon_day`), never by line number.

## Checks to run before committing

Run `just check`, or by hand:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check licenses
python3 port/tools/ledger-check.py
```

After adding or removing a Gramps unit to track, run `just ledger-gen` (`python3 port/tools/gen-ledger.py`): it adds missing lines and never overwrites the status, deviations or proof of an existing line.
