# Porting rules

- Never modify `upstream/`. Recreate it with `just fetch-upstream`.
- Port 1:1. Every Rust module names, in its header comment, the Gramps file it ports (for example `//! Port of gramps/gen/lib/date.py`), and ports that file's test cases under their Gramps names.
- Every deviation from Gramps is either a decision recorded in `port/notes.md` with its reason, or a ledger line that is not `verified`. An unrecorded deviation is a bug.
- No fix without a test that fails without it.

## Porting a unit, step by step

1. Find the unit's line in `port/ledger/units/` and read the Gramps module and its tests in `upstream/`.
2. Port the module and its test cases, under their Gramps names.
3. Record any deviation in `port/notes.md`, under the unit's milestone.
4. Update the unit's line: status, deviations, and the most precise passing test as proof.
5. Run `just check`.
