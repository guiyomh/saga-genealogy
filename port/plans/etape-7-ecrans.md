# Stage 7, screens D8 to D31

Status: approved by the user on 2026-12-22, with the proposed answer to each of the six questions below: `.gpkg` and CSV left out of D8, the demo tree kept (a copy of `example.gramps` in Saga's user data directory), the per-tree menu as listed; the Gramps copyright line kept in D31 as `COPYRIGHT_MSG` writes it, without "D'après"; the first person of an empty tree becomes the home person; styled notes keep and shift their styles, the toolbar later; the lists' columns kept for the session only; D1's late changes done in batch 8, with Inter for the IDs (no new font). Batch 12 approved on 2026-12-22 with the proposed answers to questions 7 to 10: the "why this pair" panel compares the two people side by side without a part per criterion; a family merge starts from "Merge with…" in the family view; no Stop in check and repair, the progress shown step by step; the other merges later, from the lists. Follows batches 1 to 7 of `port/plans/etape-7.md`, all in `main`.

The user asked on 2026-12-22 to build the mockups D8 to D31 of the canvas "Saga — maquettes d'interface" (rows two and three, approved one by one by the user, see the mockups session's note) in `crates/saga-app`, with several subagents in parallel. The principles of `port/plans/etape-7.md` hold unchanged: the engine decides and the interface shows, view models apart from views (tested with plain `cargo test`), every change one transaction with undo, the interface stays responsive on the tree of 100,000 people, every overlay `occlude()`s, every interface string goes through `tr` or `gramps`, every deviation from Gramps and every Saga addition is recorded in `port/notes.md`, M7.

D9 (Preferences) was not in this plan; the user asked for it on 2026-12-22 and it was built in M7 (see "Where stage 7 stands" below).

## Batch 8: shared pieces (done first, by the coordinating session)

So that the batches after it run in parallel without touching the same files.

- **The rail of eleven entries** (`saga_app::shell::section::Section`): People, Families, Tree, Events, Places, Sources, Media, Notes, then a separator and Search, Import and export, Tools, as the mockups' rail. Families stays the family view (D6). An entry whose screen is not built yet is shown disabled.
- **The list scaffolding** (`saga_app::records::list`, new): one GPUI view for the list screens of D12 to D16. Columns with a header that sorts on click (ascending, descending), virtualised rows (`uniform_list`), optional depth and expand for a hierarchy (D13), quick filter chips, a text filter, the count in the title, a "+ New" button, selection, the detail panel on the right, a double click that opens the editor. What each list shows comes from a plain Rust model (`ListModel`: columns, rows, filters, detail) built without GPUI, so that batch 10 writes models and their tests, not views. It emits `ListEvent::{Open, New, Selected}`; the workspace routes them.
- **Routing in the workspace**: `Workspace::open_object(kind, handle)` and `new_object(kind)` open today's editors (record, family, event), so that a list can open an object before batch 11 rebuilds the editors; one `Entity<ListView>` per list section, refreshed on `changed`.
- **The empty state** (`saga_app::ui::empty_state`, new): one sentence, one main action, an import shortcut, as D30 asks every empty view to do.
- **The welcome screen out of `shell.rs`** (`saga_app::shell::welcome`, new), so that batch 9 does not touch `shell.rs`.
- Every new module of batches 9 to 11 exists as a stub in `lib.rs`, so that `lib.rs` does not conflict.
- **D1's changes of 2026-12-22** (the mockups session's note), since they touch the person list in `shell.rs`: the search field with a magnifier ("Name, year, place"), the caption "Civil status" over a one-line segmented filter (Complete, Partial, Without source, each with its light), a border under that block, and one round light in the person header's civil status badge instead of one bar per event. See question 6.

## Batch 9: welcome, lock, failed import, empty tree, About (D8, D28 to D31)

Files: `welcome.rs`, `empty_state.rs`, `session.rs`, `about.rs` (new), `lock_dialog.rs` (new), `exchange.rs` and `exchange_view.rs` (the failed import only), `app.rs` (the About item), `tests/welcome_test.rs` (new).

- **D8 welcome**: New (⌘N), Open… (⌘O), Import… (⇧⌘I, into a new tree, `import_new_db`), the recent trees as a table (name and path, people and families counts, last opened, state: last opened, locked), a per-tree menu, the drop zone for an import into a new tree. Gramps: `gramps/gui/dbman.py` (`DbManager`: the columns of its list, its Load, Rename, Delete, Repair, Close Window, with their questions) and `gramps/cli/clidbman.py` (`CLIDbManager.current_names`, `is_locked`, `remove_database`, `rename_database`, `break_lock`). The counts come from each tree's metadata, read without opening it for writing.
- **D28 locked tree**: the question of `DbManager.__ask_to_break_lock` ("Break the lock on the '%s' database?" with Gramps' text), as a dialog in the window, Cancel by default; the holder and the time read from the lock as `CLIDbManager.is_locked` and `get_locker` of `gramps/gen/db/utils.py`; the "Locked" badge in the recent list.
- **D29 failed import**: the error of the importer, the first lines of the file, "nothing was added" and the new tree removed (already the rule of batch 6), with Copy the details, Choose another file…, Close. The "imported with warnings" case stays D3's report.
- **D30 empty tree**: "Add the first person", which opens the person editor and makes the person the home person (a Saga addition: Gramps never sets the home person by itself), and Import a file…; each empty list of batch 10 uses the same component.
- **D31 About**: Saga's version and commit, the system, the interface language and its catalogue, AGPL v3, the Gramps copyright and translators lines (`gramps/gui/aboutdialog.py`, `gramps/gen/const.py`: `COPYRIGHT_MSG`), Copy the version information, links to the site, the source code, the authors and the components' licences.

## Batch 10: list views (D12 to D16)

Files: `event_list.rs`, `place_list.rs`, `source_list.rs` (sources, citations and repositories as three tabs), `media_list.rs`, `note_list.rs` (all new), `list_view.rs` (owned by this batch after batch 8), `tests/lists_test.rs` (new).

- Each model ports the columns, their texts and their sort keys of Gramps' tree models: `gramps/gui/views/treemodels/eventmodel.py`, `placemodel.py` (`PlaceTreeModel` for the hierarchy, `PlaceListModel` for the list), `sourcemodel.py`, `citationtreemodel.py` and `citationlistmodel.py` (`citationbasemodel.py`), `repomodel.py`, `mediamodel.py`, `notemodel.py`; the views of `gramps/plugins/view/` (`eventview.py`, `placetreeview.py`, `placeview.py`, `sourceview.py`, `citationlistview.py`, `repoview.py`, `mediaview.py`, `noteview.py`) for their default columns, their actions and their delete questions.
- The quick filter chips and the "+ Rule" of the mockups are the fields of Gramps' sidebar filters (`gramps/gui/filters/sidebar/_eventsidebarfilter.py` and the others), run by `saga_calc::filters` (its event, place, source, citation, repository, media and note rules are in `main`).
- The detail panel on the right of each list (participants, enclosed places, citations of a source, framed people of a media, what a note is attached to) reads the back references (`find_backlink_handles`).
- D15 media: the thumbnail grid (batch 7's cache) and the list; "+ Add files" ports `AddMedia` of `gramps/gui/editors/addmedia.py` (one media per file, title from the file name, MIME type, path relative to the base path); the "Not attached" and "File not found" chips.
- D13 places: the hierarchy by default, the list as a tab. The "Map" tab is not built (no map in v1).
- "Columns" (`gramps/gui/columnorder.py`): show, hide and order the columns, kept for the session only until the preferences of M9.
- Deleting from a list: Gramps' questions of each view (`_message1_format`, `remove_object_from_handle`, `_in_use_prompt`).

## Batch 11: editors (D17 to D22)

Files: `editor.rs` (the shared parts: the frame, the right column of counted sections, the tags field), `record_editor.rs`, `family_editor.rs`, `media_editor.rs` and `note_editor.rs` (new), the editor functions of `shell.rs` (`OpenEditor`, `Return`, `open_record`, `record_editor_event`, `open_object`, `new_object`), `edit.rs` (save rules), `tests/editors_test.rs` (new).

- One dialog per object, Gramps' notebook tabs becoming counted sections in a right column (the mockups' "Attached to the family", "Attached to the place"…), each section opening the list it holds; every save one transaction with undo, as the D7 event editor.
- D17 family: `gramps/gui/editors/editfamily.py` (the children table with each one's relationship to the father and to the mother, `EditChildRef`; Sort by birth; the relationship type; private; events, citations, attributes, notes, media, LDS ordinances counted).
- D18 place: `editplace.py`, `editplaceref.py`, `editplacename.py` (names with language and date, enclosed by with dates, the title computed by `display_place`, latitude and longitude with "Paste coordinates" checked by `gramps/gen/utils/place.py` `conv_lat_lon`). "Choose on the map" is not built.
- D19 source: `editsource.py` (repositories with call number and media type, `EditRepoRef`; data, notes, media; the citations that use it).
- D20 repository: `editrepository.py` (address, internet links, notes, the sources it holds).
- D21 media: `editmedia.py`, `editmediaref.py` (path relative to the base path, MIME type, date, framed people and objects with their regions in percent, citations, attributes, notes, what uses it).
- D22 note: `editnote.py` (type, preformatted, tags, what it is attached to). The formatting toolbar of the mockup (bold, italic, underline, font, size, colour, background, link) is the `StyledTextEditor` of `gramps/gui/widgets/styledtexteditor.py`: see question 4.
- Tags on every object: `gramps/gui/editors/edittaglist.py` (choose among the tree's tags, create one).

## Batch 12: duplicates, merge and tools (D10, D11, D11 bis, D23 to D27)

Stage 6's merges and tools are in `main` (151ca28), merged into this branch. Two parts, one subagent each, started while batches 9 to 11 run: the merges (`dupes_view.rs`, `merge_view.rs`, the "Merge with…" entries of the sheet and the family view, `Workspace::open_duplicates` and the merge methods of `shell.rs`, `tests/merge_test.rs`) and the tools (`tools_view.rs`, the Tools section of `shell.rs`, `tests/tools_test.rs`). Batch 8's stubs give both the module names and `Workspace::open_duplicates`. It uses `saga_calc::merge` and `saga_calc::tool` and changes neither.

- **D10 find duplicates** (`saga_calc::tool::finddupes::DuplicatePeople`, gramps/plugins/tool/finddupes.py and finddupes.glade): the threshold (Low, Medium, High: Gramps' 0.25, 1.0 and 2.0), the soundex option, the pairs sorted by score, each with "Compare and merge…". The "why this pair" panel of the mockup: see question 7.
- **D11 merge two people** (`MergePersonQuery`, gramps/gui/merge/mergeperson.py `MergePerson`): choose the base, the rows that differ coloured, name, gender, Gramps ID, birth, death, parents and families as Gramps' dialog chooses them (the name that goes becomes an alternate name, as `Person.merge` does). The "Add?" rows for events, sources (citations), media, and notes, addresses, attributes and links (a deviation approved by the user): an item ignored is removed from a copy of the person that goes before `MergePersonQuery` runs, so it is not combined and stays in the tree, unlinked; families are always reattached. One transaction, "Merge Person", undoable. Opened from D10 and from the person sheet ("Merge with…", choosing the other person by search, as Gramps' person view merges two selected people).
- **D11 bis merge two families** (`MergeFamilyQuery`, gramps/gui/merge/mergefamily.py): base, father, mother, relationship type, Gramps ID; the warning when differing fathers or mothers are merged as people too; children combined; the same "Add?" rows for events, citations, media, notes and attributes. Opened from the family view ("Merge with…", choosing the other family): see question 8.
- **The Tools section** (D23 to D27): the rail's Tools entry shows the tools ported at M6 grouped by Gramps' tool categories (Family Tree Repair, Utilities, Analysis and Exploration…), each opening its screen; the tools without a mockup (rebuild the secondary indexes, the reference maps, the gender statistics; merge citations; the relationship calculator) as a plain screen with their options, Run and the text Gramps shows.
- **D23 and D24 check and repair** (`CheckIntegrity`, gramps/plugins/tool/check.py): what it checks, the warning that it changes the tree, Run, then the report of `build_report` as the cards of D24, with Copy the report and Undo the repairs (the transaction's undo). Saga additions: "Make a backup of the tree first", ticked by default, which writes the Gramps XML backup of Gramps' own Backup (gramps/gui/viewmanager.py, `ViewManager.__backup`, the export of batch 6) next to the tree; the Stop button while it runs: see question 9.
- **D25 verify the data** (`Verify`, gramps/plugins/tool/verify.py): the options with Gramps' defaults (and the men and women limits), the warnings list with Mark, Mark all, Unmark all, Invert, Hide marked; the marks kept between runs as Gramps keeps them (`VerifyResults.load_ignored`, `save_ignored`: a file per tree in Saga's user data directory); double click opens the person or family.
- **D26 find loops** (`FindLoop`, gramps/plugins/tool/findloop.py): the rows parent, child, family; Open the family, Show in the tree.
- **D27 remove unused objects** (`collect_unused`, `do_remove`, gramps/plugins/tool/removeunused.py): the seven kinds to search, nothing marked at first, Mark all, Unmark all, Invert, double click opens the object, Remove the marked ones in one undoable transaction.

## How the work is split

- Batch 8 first, by the coordinating session, committed with `just check` green.
- Then batches 9, 10 and 11 at the same time, one subagent each in its own worktree, each on the files listed under its batch and nothing else. The shared files they all touch, `crates/saga-app/po/fr.po` and `port/notes.md`, M7, are merged by the coordinating session. Each subagent runs `just check` before it reports.
- Batch 12 after the merge of stage 6 (done, 151ca28), with one or two more subagents once batches 9 to 11 are merged, since it touches `shell.rs` and the rail.
- The coordinating session merges the three results, runs `just check`, launches the app on the Gramps example and asks the user to check each group by eye before proposing a commit. Nothing is merged into `main` from here: the main session does it with the user's OK.

## Questions for the user

1. **D8, what Saga cannot do yet.** The mockup imports `.gpkg` and CSV, which are not ported: leave them out of the list. "Open the demo tree" (a copy of Gramps' `example.gramps`, 2,157 people) is a Saga addition: keep it, with the copy made in Saga's user data directory? The per-tree menu: Open, Rename…, Delete the tree… (with Gramps' question) and Information are Gramps' (`DbManager`: Load, Rename, Delete, Info); Show in Finder, Export… and Remove from list are Saga additions, kept; "Duplicate" has no Gramps counterpart (its manager has Archive and Extract through RCS, not ported) and is left out; "Check and repair…" comes with batch 12.
2. **D31 About.** The note of the mockups session says the user asked to drop the "D'après Gramps" line, but the approved mockup still shows "D'après Gramps, © 2001-2006 Donald N. Allingham, © 2007-2026 The Gramps Developers". The Gramps copyright line has to stay (Saga is a derived work of Gramps, GPL): keep it without "D'après", as `COPYRIGHT_MSG` writes it?
3. **D30, the first person becomes the home person.** A Saga addition (Gramps asks nothing and sets nothing). Agreed?
4. **D22, styled notes.** Gramps' note editor edits styled text (bold, italic, underline, font, size, colours, links), kept as ranges over the text. A full styled text editor is costly in GPUI. Proposal for v1: the text, the type, "preformatted" and the tags are editable; the styles of a note are kept and shifted as the text changes, as Gramps' `StyledTextBuffer` does, and are shown; the toolbar that sets them comes later. Or plain text only, styles dropped on edit (not faithful)?
5. **Columns of the lists.** Kept for the session only until the preferences of M9, or saved now in Saga's settings file?
6. **D1's late changes.** They are outside D8 to D31 but touch the person list in `shell.rs`, which batch 8 already changes: do them in batch 8? The mockups also show the Gramps IDs in JetBrains Mono, a font Saga does not embed: keep Inter for IDs, or add JetBrains Mono (SIL OFL 1.1)?
7. **D10, "why this pair".** `DuplicatePeople` gives one score per pair, not the part of each criterion. Proposal: the panel shows the two people side by side on what the score compares (names with soundex, birth, death, parents, spouses), without a part per criterion, so that no scoring rule is copied out of `saga-calc`. Or ask the calculations session for a breakdown in `saga-calc`, or leave the panel out?
8. **D11 bis, where a family merge starts.** The mockup starts from "two families selected in the family list", but Saga's Families entry is the family view (D6), not a list. Proposal: "Merge with…" in the family view, choosing the other family by search. Or a families list (Gramps' `familyview.py`) as a tab of Families?
9. **D23, the Stop button.** Check and repair runs in one transaction on the window's thread (`DbGeneric` cannot move to another thread). Proposal: no Stop in v1, the progress shown step by step (14 steps), the run taking a few seconds on the tree of 100,000 people; recorded as a deviation from the mockup. Or Stop between steps, rolling the transaction back?
10. **The other merges.** `saga-calc` also merges events, places, sources, citations, repositories, media and notes (Gramps' `mergeevent.py`… dialogs), which have no mockup. Proposal: later, from the list views (select two rows, Merge…), with the same layout as D11. Agreed?

## Where stage 7 stands (2026-12-22)

This section lets a new session pick stage 7 up from `main` alone. Everything below is merged into `main`; the deviations are in `port/notes.md`, M7.

Done:

- Batches 1 to 7 of `port/plans/etape-7.md` and batches 8 to 12 of this plan: the shell, the person sheet, the family view, the tree, editing with undo, search, import and export, media, the welcome screen and its dialogs, the five list views, the editors, the duplicates, the merges of people and families, and the Tools section.
- The user's requests after the batches, each with its bullet in `port/notes.md`, M7: the date field after Gramps' date editor, the tree's settings, the birth and death of a new person, the sheet's association form, the menus and shortcuts (deferred actions), the rail's logo and the longer splash screen, the sheet's badges on one line, "Add a child" from the tree's menu, "Delete Person…" with a Yes/No question, the red delete links, the recent trees table and the Verify the Data options laid out again.
- D9, the Preferences window (`saga_app::preferences`, `tests/preferences_test.rs`): Gramps' eleven panels, each setting written at once; the name and place format editors under "Edit…"; the interface language (a Saga addition, in `Saga_preferences.ini`).

What remains, with the open points:

- **Not checked by eye in the running app**: the Preferences window's format editors and its Import, Colors, Genealogical Symbols, Text and Warnings panels (their tests pass). Launch the app on the Gramps example and go through each panel.
- **Preference settings**: done on 2026-12-23. Every setting drawn has an effect, and the ones left out have no reader in Gramps or no place in Saga; see "Every setting drawn has an effect" in `port/notes.md`, M7.
- **M9**: Saga's own catalogues for the languages other than French and English.
- **Left for later by the user**: downloading the remote images of a tree into a folder of its own; the Compact and Expanded tree styles; the other merges (events, places, sources, citations, repositories, media, notes) from the lists (question 10); the formatting toolbar of the note editor (question 4); saving the lists' columns (question 5); the places' Map tab.
- **Ledger**: `gramps/gui/utils.py` and `gramps/gen/utils/maclocale.py` stay `partial` (their lines say what is missing); the GTK units of `gramps/gui` are `n/a`, each naming the Saga module that follows it.
