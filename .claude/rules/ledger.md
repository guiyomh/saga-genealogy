---
paths:
  - "port/**"
---

# Ledger and notes

- The ledger (`port/ledger.md` and `port/ledger/units/`) is the record of the port of Gramps, closed on 2026-12-31. No unit is left to port, and new work does not go there: ideas are GitHub issues, features have their specification in `docs/specs/`.
- It still says where each part of the core comes from and which test proves it. When a test named as a proof is moved, renamed or replaced, correct the line in the same change; `just ledger-check` checks the form of the lines, not that the test exists.
- `port/notes.md` groups decisions and pitfalls by milestone.
