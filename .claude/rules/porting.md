# Porting rules

- Never modify `upstream/`. Recreate it with `just fetch-upstream`.
- Port 1:1. Every Rust module names, in its header comment, the Gramps file it ports (for example `//! Port of gramps/gen/lib/date.py`), and ports that file's test cases under their Gramps names.
- Every deviation from Gramps is either a decision recorded in `port/notes.md` with its reason, or a ledger line that is not `verified`. An unrecorded deviation is a bug.
- No fix without a test that fails without it.
- 1:1 is the method, not the goal. A part whose port is done may be detached from Gramps, only by a decision of the user recorded in `port/notes.md`; see "Leaving Gramps" in `port/plans/usecases.md`. Until then it follows Gramps.
- An error of Gramps that loses, exposes or misreads data is not kept in silence: tell the user, and propose the correction as a recorded deviation.

## Porting a unit, step by step

1. Find the unit's line in `port/ledger/units/` and read the Gramps module and its tests in `upstream/`.
2. Port the module and its test cases, under their Gramps names.
3. Record any deviation in `port/notes.md`, under the unit's milestone.
4. Update the unit's line: status, deviations, and the most precise passing test as proof.
5. Run `just check`.
