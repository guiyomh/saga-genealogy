# A tree shared between computers

Asked by the user on 2026-12-25: one computer has the tree and serves it, two, three or more others on the same network type its address, and everybody edits the same tree at once. The user approved the mock-ups of every screen, for the side that shares and the side that joins, before any code. How it works is in `port/notes.md` (M9).

Each step is tried by the user between two computers; nothing is merged without their agreement.

| Step | What it brings | State |
|---|---|---|
| 1. Share and join, reading only | The "Collaboration" box, names, address, codes, encryption, band and frame | Coded, to be tried |
| 2. Edit together | A record being edited is locked for the others; changes are seen at once; everyone undoes only their own actions | To do |
| 3. When something goes wrong | Typing kept when the network is cut, the choice between two versions of a record, sharing stopped during an edit | To do |
| 4. Finish | User guide in both languages, full tests, merge | To do |

## Step 2, what is known

- The owner's Saga alone writes the file. A guest sends a transaction, each object with its old and new state (`DbTxn`); it is refused when an object is no longer in its old state.
- Settings, bookmarks, name groups and batch transactions are not in the objects of a `DbTxn`: imports and tools stay on the owner's computer at first.
- The editors write without looking whether the object changed since they opened, and the screens do not follow a change from outside.
- Two computers can give the same new ID.
- A record is freed on save, on cancel, on disconnection, when the sharing stops, and after ten minutes without typing, what was typed being kept.
