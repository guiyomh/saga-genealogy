# A tree shared between computers

Asked by the user on 2026-12-25: one computer has the tree and serves it, two, three or more others on the same network type its address, and everybody edits the same tree at once. The user approved the mock-ups of every screen, for the side that shares and the side that joins, before any code. How it works is in `port/notes.md` (M9).

Each step is tried by the user between two computers; nothing is merged without their agreement.

| Step | What it brings | State |
|---|---|---|
| 1. Share and join, reading only | The "Collaboration" box, names, address, codes, encryption, band and frame | Coded, to be tried |
| 2. Edit together | A record being edited is locked for the others; changes are seen at once; everyone undoes only their own actions; each guest may edit or only read | Coded, to be tried |
| 3. When something goes wrong | Typing kept when the network is cut, the choice between two versions of a record, sharing stopped during an edit | To do |
| 4. Finish | User guide in both languages, full tests, merge | To do |

## Step 3, what is known

- When the connection is lost, an open editor stays open and its save is refused; a tree nobody was editing becomes read-only.
- A form that shows what someone else has changed since is not saved: a message says so. The window to choose between the two versions takes its place.
- When the sharing stops during an edit, the tree closes and the typing is lost.
- A guest does not see the media files yet.
