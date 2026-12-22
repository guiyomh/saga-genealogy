# Stage 7: user interface v1

Status: approved by the user on 2026-12-21, with the proposed answers to the seven questions below (recorded in `port/notes.md`, M7). Batch 1 committed (c0d376f). Batch 2 committed (fde0e95). Batch 3 committed (b0d6448). Batch 4 in two parts: the first (write methods, editors' rules, undo and redo, deleting a person) is committed (20fcac8); the second (the editors, adding relatives, reordering, the tree menu) is committed (cdaa036). Batch 5: the free-text search is committed (288ad56); `main` is merged in, and the rule bar is committed (15fcbab). Batch 6 (import and export with progress, D3) and batch 7 (media and the document view, D5) are committed together.

Work plan of milestone M7 (`port/ledger.md`): the person sheet, the family, entering events and sources, the tree view, search, and import and export, in a new crate `crates/saga-app` on GPUI and gpui-component. Done when the v1 screens are usable end to end on the M3 and M4 test files and on the synthetic tree of 100,000 people, every M7 ledger line is `verified` or carries a recorded reason, every deviation from Gramps behaviour is in `port/notes.md`, M7, and `just check` passes with `saga-app` in the workspace.

The screens follow the M7 mockups (canvas "Saga — maquettes d'interface", direction A + B: B's airy style, Poppins for titles and names, Inter for text, fir green `#0f6a62` on `#f4f5f2`, with A's tooling): D1 person sheet, D2 search, D3 import and export, D4 and D4 bis tree with preview and action menu, D5 document full screen, D6 family view, D7 event and source entry. The prototype of stage 6 (`prototypes/gpui/`, removed from `main` by d6af647 and kept in the history at 65e07e4) is the starting point for the shell, the list and the tree; its lessons are in `port/plans/etape-6-framework.md`.

## Principles

- **The engine decides, the interface shows.** `saga-app` holds no genealogy rule of its own. Names, places, dates, sorting, relationships and `probably_alive` come from `saga-calc` (through `ReadDb` and its displayers) and `saga-date`; reading and writing from `saga-db`; import and export from `saga-xml` and `saga-gedcom`. Where Gramps keeps a rule in its GTK code (`gramps/gui/`), the rule is ported into `saga-app` under a module that names the Gramps file and function it ports, with its test, as the M1 list of "non-graphical logic in `gramps/gui`" asks (see "Gramps rules found in `gramps/gui`" below).
- **View models apart from views.** Each screen has a plain Rust view model (`crates/saga-app/src/model/`: the person list, the sheet, the family, the tree, the search results, the entry form) built from the database without GPUI, and a GPUI view that draws it. View models are tested by ordinary `cargo test` on `example.gramps` and the M4 files; views by GPUI's headless test context (`gpui::TestAppContext`, `VisualTestContext`): open a tree, click a person, enter an event, undo.
- **Every change is a transaction.** Each edit (a person, a family, an event with its citation…) is one `saga-db` transaction with a message, as Gramps' editors commit one `DbTxn` each, so Edit > Undo and Redo (`DbGeneric::undo`, `redo`) undo it as one step. Views refresh on the database signals (`person-update`, `family-add`…), through a port of `gramps/gen/utils/callman.py`.
- **The interface stays responsive.** Opening a tree, importing and exporting run on a background thread; the window shows at once and the list fills in. The 100,000-person tree must open in about a second, scroll at 60 Hz and move between people in a few milliseconds, as the prototype did.

## Batches

Each batch is usable on its own, ends with its tests, its ledger lines and its deviations in `port/notes.md`, M7, `just check` green, and a commit proposed to the user.

### Batch 1: application shell

- `crates/saga-app` (workspace fields and lints, `#![forbid(unsafe_code)]`, binary `saga-app`), GPUI and gpui-component pinned to exact versions in `saga-app` only, `gpui_platform` with its `font-kit` feature, a logger installed at start (see Dependencies). Poppins and Inter embedded with `TextSystem::add_fonts`, their OFL licence files next to them and in `NOTICE`.
- The window and its frame: the left rail of the mockups (Sheet, Family, Tree, Search, Import and export), the title bar with the tree's title, back and forward, the ⌘K field (wired in batch 5), a status line.
- The menu bar from the start, as the user asked after trying the prototype (`App::set_menus`): **File** with New… (save dialog, `saga_db::utils::create_database`), Open… (native dialog, `App::prompt_for_paths`, `.saga` files), Open Recent (the recent files of `saga_db::recentfiles`, most recent first, with Clear Menu), Close, Import… and Export… (wired in batch 6); **Edit** with Undo and Redo (wired in batch 4); **View**; **Window**; **Help** with About. Standard macOS shortcuts (⌘N, ⌘O, ⌘W, ⌘Z, ⇧⌘Z). Opening ports the GUI side of `gramps/cli/grampscli.py` and `gramps/cli/arghandler.py` (open a tree given on the command line, lock handling with Gramps' messages: "Database is locked", break the lock or not), and moves the file to the top of the recent list.
- A splash screen at launch (the user's request, 2026-12-21): a small borderless window, centred, in the mockups' style, with Saga's name and logo, its version, the AGPL and Gramps credit line, and a status line ("Loading preferences…", "Opening Famille Delorme…") fed by the start-up steps. It shows at once, stays while the preferences load and while the tree given on the command line or the last tree opens (on a background thread), and closes when the main window has drawn its first frame, with a short minimum time so that it does not flash on a fast start (question 7). Its design is added to the mockups before it is built. Gramps shows no splash screen at start (its `splash.jpg` is only the picture of the Tip of the Day dialog, `gramps/gui/tipofday.py`), so this is an interface addition with no Gramps counterpart, recorded in `port/notes.md`, M7.
- The state before a tree is opened: a welcome screen with New, Open and the recent files. This is the role of `gramps/gen/db/dummydb.py` (see question 4).
- `saga-db`: a light read of the person list, `DbGeneric::get_person_list_rows` (or a name the stage 5 owners prefer), one query on the `person` table's `handle`, `gramps_id`, `surname`, `given_name` and `gender` columns, with the indexes it already has, so the list of 100,000 people no longer reads 100,000 JSON objects. Tested against `iter_people` on `example.gramps`. Recorded in `port/notes.md`, M7, as a Saga addition (Gramps' person view reads through its own cursors).
- **Checks of the first batch**, as the framework study asks: a headless UI test with `TestAppContext` (open `example.gramps` imported to a temporary `.saga`, the list shows 2,128 rows, a click selects); what a screen reader sees (VoiceOver on macOS: whether GPUI 0.x exposes the list and buttons through AccessKit). Both results go into `port/notes.md`, M7; if accessibility is missing in GPUI, the gap is recorded and reported, not worked around.
- Documentation: building on macOS needs Xcode's Metal Toolchain (`xcodebuild -downloadComponent MetalToolchain`), in `README` or `docs/`, and the CI decision of question 1.

### Batch 2: person list and the read-only person sheet (D1)

- The person list beside the sheet, virtualised (`uniform_list`), sorted with `saga_calc::sort` (surname, then given name, ICU collation), grouped by surname with counts, with the quick filters of D1 (complete, partial, without source) computed lazily for visible rows only. Typing filters on name and Gramps ID, as in the prototype.
- The person sheet as one scrolling page (D1, the user's preferred form over tabs): name displayed by `saga_calc::display_name` with the user's name format, Gramps ID, Sosa number from the home person (`get_default_person`), gender; vital events (birth, baptism, death, burial, with `get_birth_or_fallback` and the like from `saga_calc::utils_db`) and marriages with the spouse card; all events with date (`saga_date::datehandler::display`), place (`saga_calc::display_place`), description, role, witnesses (other participants with their role), citations and the confidence of each; names (primary and alternates); associations (`PersonRef`); media (titles and thumbnails, see batch 7); notes; the small tree. On the right, the Familles panel: parents and siblings, then each union with spouse and children, in Gramps' family order.
- Navigation: every person is clickable; back and forward history (Gramps' `History` of `gramps/gui/navigator`… is `n/a`; the behaviour is the same: a list with a cursor); the active person is remembered per tree in the tree's metadata.
- `FormattingHelper` of `gramps/gen/utils/libformatting.py` (`format_person`, `format_relation`, `get_place_name`): the formatting of the short person and family cells, used by the list, the tree boxes and the family panel. Ported with a test on `example.gramps`; the `libformatting.py` line goes to `verified`.
- Relationship to the home person under the name (`saga_calc::relationship`, `get_one_relationship`), as the mockup's "Sosa 22 de Yann Tanguy".

### Batch 3: family view and tree view (D6, D4, D4 bis)

- The family view (D6): both spouses with their parents, the relationship type, the marriage and other family events with their sources, the children in order with their relationship to each parent (birth, adopted…), other unions of each spouse, notes and documents. Reordering children by drag (`Family.set_child_ref_list`) and reordering a person's families and parent families: the rule of `gramps/gui/widgets/reorderfam.py`. Reordering is an edit and is enabled once batch 4 lands.
- The tree view (D4): an ancestor tree of a chosen number of generations (− 4 +) with descendants of the active person (children row), drawn as a GPUI canvas with zoom and pan; boxes coloured by gender and alive status, porting `color_graph_box` and `color_graph_family` of `gramps/gui/utils.py`. Click shows the preview sidebar (facts, family, sources); double click centres on the person.
- D4 bis: the action menu on right click (open the sheet, edit, add father, mother, spouse, child; the adding actions are enabled in batch 4). The mockup's radial look is attempted; if GPUI makes it costly, a plain context menu (gpui-component `ContextMenu`) is used and the choice recorded.

### Batch 4: editing with undo and redo (D7)

- Editors, each committing one transaction: person (names, gender, events, attributes, notes), family (spouses, relationship type, children, events), event with its place, participants and roles (D7), source and citation (page, date, confidence, notes, an online link as a URL attribute or note as Gramps stores it), place (create a place under another, as D7 proposes "Create the place … under Lanvézec"), repository, note. Dates are typed and parsed live by `saga_date`'s parser in the user's language, with the "Understood as: between 3 February 1911 and 5 February 1911 · Gregorian · regular" line of D7 drawn from the parsed `Date`.
- Add father, mother, spouse, child from the sheet, the family and the tree. Delete a person, a family, an event, with Gramps' confirmations and its reference cleanup (`gramps/gen/utils/db.py` and the `remove_*` of `DbGeneric`).
- The Gramps rules of `gramps/gui/editors/` listed in M1 (below), each with a test.
- Edit > Undo and Redo, their labels taken from the transaction message ("Undo Add Event"), as Gramps' `undo_callback` and `redo_callback`; the undo history is per session, as in Gramps.
- `gramps/gen/utils/callman.py`: the `CallbackManager` that connects an open editor or view to the signals of the objects it shows, so that a view refreshes when another edit or an undo changes them. Ported with a test.
- "Save and add another" and the draft of D7 are interface features without a Gramps counterpart; the draft is kept in memory only.

### Batch 5: search (D2)

- ⌘K opens search everywhere: a Gramps ID goes to that object; free text matches people (name, with `soundex` as an option), events, sources, places and notes, grouped by type with counts, with the preview pane of D2.
- The rule bar of D2 ("name contains", "an event at", "date between"), saved as a custom filter: these are the filter rules of `gramps/gen/filters/`, which the other stage 6 session ports into `saga-calc` (batches 7 and 8 of `port/plans/etape-6-calc.md`). This part of batch 5 waits for their merge into `main`; until then the free-text search runs alone (see question 5).
- Search must answer on the 100,000-person tree in a few tens of milliseconds per keystroke; the person part goes through the light list of batch 1, the rest through `saga-db` queries on the indexed columns.

### Batch 6: import and export with progress (D3)

- Import… (File menu and the D3 screen, with drop of a file): Gramps XML (`saga_xml::importxml`), GEDCOM (`saga_gedcom::importgedcom`), GeneWeb (`saga_gedcom::importgeneweb`), into the open tree or into a new `.saga` file (`import_new_db` of `gramps/cli/clidbman.py`, which waits for M7). The report of D3: counts by object type from `ImportInfo`, then the warnings and errors to examine, from `ImportInfo::messages` and the GEDCOM `notify_error`.
- Export… : Gramps XML (compressed or not) and GEDCOM 5.5.1, with the GEDCOM options already ported. The content choices of D3 (whole tree, ancestors of the active person, a saved filter, living people hidden, private records left out) are Gramps' export proxies, which the other stage 6 session ports (batch 9): until they are merged, export is whole tree only (question 5).
- Progress: the importers and exporters have no progress callback today (`saga_xml::importxml` records "no progress callback" as an M3 deviation). Progress needs a hook in `saga-xml` and `saga-gedcom` (a `User`-like trait with `begin_progress`, `step_progress`, `end_progress`, as `gramps/gen/user.py`), which is the GUI's `User` that `gen/user.py` leaves for M7. This touches the format crates; it is additive and tested, and proposed to the user before it is done. Imports and exports run on a background thread, the window stays usable read-only, and cancelling an import rolls the transaction back as a failed import does.
- `rename_database` and `icon_values` of `clidbman.py`: rename a tree (its title in metadata) from the File menu; `icon_values` has no use without Gramps' tree manager and becomes `n/a` on that line, with its reason.
- The "find duplicates" link of D3 waits for `gramps/gen/merge` and `plugins/tool/finddupes.py`, not started: hidden in v1.

### Batch 7: media and the document view (D5)

- Thumbnails in the sheet and full-screen document view (D5): image with zoom, black and white, previous and next; the source and citation, the people linked to the image, the transcription (a note). Regions linking people (`MediaRef` rectangles) are shown and can be drawn.
- `gramps/gen/utils/image.py` (`resize_to_jpeg`, `image_size`, `image_dpi`, the crop helpers) and `gramps/gen/utils/thumbnails.py` (thumbnail path and cache in Saga's user data directory, sizes, regions); the external thumbnailers of `get_thumbnailers` (video, PDF through GTK) are not ported, and the line says so. This batch needs an image dependency (question 2); it can slip after v1 if the user prefers (question 6).

## M7 ledger lines

| Unit | Today | Plan |
|---|---|---|
| `gramps/gen/db/dummydb.py` | M7, todo | Batch 1: question 4 |
| `gramps/gen/utils/callman.py` | M7, todo | Batch 4: ported, `verified` with its test |
| `gramps/gen/utils/libformatting.py` | M7, partial (`ImportInfo` done) | Batch 2: `FormattingHelper` ported, `verified` |
| `gramps/gen/utils/image.py` | M7, todo | Batch 7: ported, `verified` |
| `gramps/gen/utils/thumbnails.py` | M7, todo | Batch 7: ported without the external thumbnailers, `verified` with that deviation recorded |

Lines of other milestones that M7 finishes: `gramps/cli/arghandler.py` (opening a tree from the GUI, batch 1), `gramps/cli/clidbman.py` (`import_new_db`, `rename_database`, `icon_values`, batch 6), `gramps/cli/grampscli.py` (progress, name formats, preferred researcher and signals that wait for the GUI, batches 1, 4 and 6), `gramps/gen/user.py` (the GUI's user, batch 6). Each line's deviations column is updated; their milestone stays.

The `gramps/gui` units stay `n/a`: the interface is new, as the framing decided. The rules they hold are ported where they are used, below.

## Gramps rules found in `gramps/gui`

From the M1 list in `port/notes.md`, the ones M7 takes, each ported with a test into `saga-app` (or into `saga-db` where it is a data rule, with the user's OK) and each named in its module header:

| Gramps | Rule | Batch |
|---|---|---|
| `gramps/gui/editors/editfamily.py`, `EditFamily.check_for_existing_family`, `EditFamily.save` | refuse a parent listed as their own child, an empty family, a duplicate ID; warn of an existing family with the same parents | 4 |
| `editfamily.py`, `north_american_child`, `latin_american_child`, `ChildEmbedList.north_american`, `latin_american` | surname guessing for a new child or parent, by `behavior.surname-guessing` | 4 |
| `gramps/gui/editors/editperson.py`, `EditPerson._given_focus_out_event` | gender guessed from the given name (`GenderStats.guess_gender`) | 4 |
| `gramps/gui/editors/editplacename.py`, `validate_iso` | place name language code check | 4 |
| `gramps/gui/editors/editprimary.py`, `_uses_duplicate_id`; `editreference.py`, `check_for_duplicate_id` | refuse a duplicate Gramps ID | 4 |
| `gramps/gui/utils.py`, `color_graph_box`, `color_graph_family` | colours of tree boxes | 3 |
| `gramps/gui/widgets/reorderfam.py` | reorder families and parent families | 3 |

The `filtereditor.py` and `gramps/gui/merge/` rules stay with M6.

## Translations

The mockups are in French, Saga's interface strings are new. Proposal (question 3): every interface string is written in English in the code and goes through `saga-i18n`'s `tr`; where Gramps has the same wording (event types, roles, "Undo %s", the import messages, the lock dialog…) its msgid is reused, so the Gramps `.po` files translate it; Saga's own strings get a French catalogue in `saga-app` now (the developer's language), the other languages at M9.

The interface language follows the environment, and on macOS the system settings, as in Gramps (`gramps/gen/utils/maclocale.py`, added after the user's first test, 2026-12-22). A Settings window (Saga > Settings…, ⌘,) with the interface language, which the user asked for on 2026-12-22, is not in this stage: Gramps has no such setting, and it lands at M9 with Saga's other catalogues (`port/notes.md`, M7).

## Testing

- `cargo test -p saga-app`: view models on `example.gramps`, the M4 GEDCOM test files and `data.gramps`; headless UI tests with `TestAppContext` for each batch's flows (open, navigate, edit and undo, search, import).
- By hand, at the end of each batch: the M3 and M4 test files, and the synthetic tree of 100,000 people (`port/tools/synthetic-tree.py`, written into `private/` of this worktree). Times for opening, scrolling, moving and searching are recorded in `port/notes.md`, M7, against the prototype's.
- No real family tree outside `private/`; screenshots for the notes use the synthetic tree or the Gramps examples only.

## Dependencies

To approve one by one before adding (the plan adds none by itself):

| Crate | Licence | Why | Batch |
|---|---|---|---|
| `gpui`, `gpui_platform` (0.3, exact pin, `font-kit` feature) | Apache-2.0 | The framework, approved for the prototype | 1 |
| `gpui-component` (1.1, exact pin) | Apache-2.0 | Lists, inputs, menus, dialogs, approved for the prototype | 1 |
| `log` | MIT or Apache-2.0 | GPUI logs through it; probably already in the lock file through GPUI | 1 |
| `env_logger` (or `simplelog`) | MIT or Apache-2.0 | A logger, as the framework study asks | 1 |
| `image` (with JPEG and PNG only) | MIT or Apache-2.0 | `image.py` and `thumbnails.py`: resizing and thumbnails; GPUI may already pull it | 7 |
| Poppins, Inter (fonts, not crates) | SIL OFL 1.1 | The mockups' fonts, embedded in the binary | 1 |

`gpui-component` pulls about 500 crates; `cargo deny check licenses` must pass with them in the main lock file (the 0BSD, BSL-1.0 and CC0-1.0 licences are already allowed). The workspace's `rust-version` (1.85) is checked against GPUI's and raised if needed, with the reason.

## Working alongside the other sessions

- `crates/saga-calc` is extended by the stage 6 session (filters, then proxies) on `claude/stage6-calc-35083b`. This stage uses it and does not change it; anything missing there is reported to the user. Search rules (batch 5) and export choices (batch 6) wait for that session's merge.
- `saga-db` gets one addition in batch 1 (the light person list), and possibly the data rules of `editfamily.py` and the duplicate ID check, with the user's OK. `saga-xml` and `saga-gedcom` get a progress hook in batch 6, with the user's OK.
- This stage edits the M7 lines of the ledger, the lines listed above, the M7 section of `port/notes.md`, and `crates/saga-app`.

## Questions for the user

1. **`just check` and CI.** With `saga-app` in the workspace, `cargo clippy --workspace` and `cargo test --workspace` build GPUI: on macOS that needs the Metal Toolchain, on Linux the X11, Wayland, xkbcommon, fontconfig and Vulkan development packages, and every run builds about 500 more crates. Proposal: keep `saga-app` in the workspace and have CI install those (an `apt-get install` step on Ubuntu, `xcodebuild -downloadComponent MetalToolchain` on macOS, or GPUI's `runtime_shaders` feature on CI only); alternatives: a Cargo feature or `default-members` that leaves `saga-app` out of `--workspace` runs (which goes against "`just check` builds it"), or macOS-only CI for `saga-app`. Which one?
2. **Dependencies.** The table above: approve each (GPUI and gpui-component in the main workspace, a logger, `image` for batch 7, the two fonts)?
3. **Interface strings.** English msgids through `saga-i18n`, Gramps msgids reused where the wording is Gramps', a French catalogue now and other languages at M9: agreed?
4. **`dummydb.py`.** Gramps uses an empty database object so views need no "no tree" case. In Rust the open tree is an `Option`, and the welcome screen is the "no tree" view. Proposal: the line becomes `n/a` with that reason; the alternative is a `DummyDb` implementing `saga_calc::ReadDb` in `saga-app`.
5. **Waiting on filters and proxies.** Batch 5's rule bar and batch 6's export choices need the filters and proxies of the stage 6 session. Proposal: do the rest of batches 5 and 6 now and finish those parts once that branch is merged into `main`. Agreed?
6. **Media (batch 7).** The M7 scope of the cadrage does not name media, but the ledger puts `image.py` and `thumbnails.py` at M7 and the mockups have D5. Keep batch 7 in M7, or move media and the document view after v1?
7. **Splash screen.** Proposal: shown at every launch, closed when the main window is ready, shown at least 0.8 s so that it does not flash (the window itself is ready in about 0.1 s); its design drawn first as a new mockup (D0) by the mockups session, then approved by the user. Agreed, or another minimum time, or a splash only while a tree opens at start?
