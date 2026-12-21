---
paths:
  - "port/**"
---

# Ledger and notes

- The ledger (`port/ledger.md` and `port/ledger/units/`) is the only source of truth for progress. Update the unit's line in the same change as the code.
- A unit is `verified` only if the test named in its proof column exists and passes.
- Never mark a unit `removed` without a decision of the user recorded in `port/notes.md`.
- After a change to the Gramps units to track, run `just ledger-gen`: it adds missing lines and never overwrites the milestone, status, deviations or proof of an existing line. Then run `just ledger-check`.
- `port/notes.md` groups decisions, pitfalls and deviations by milestone; each non-conforming ledger line points to it.
