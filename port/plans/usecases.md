# The use case layer

A core that starts from Gramps, surrounded by an application layer that is Saga's own; the core then leaves Gramps one part at a time ("Leaving Gramps" below). The user chose this direction on 2026-12-23, after a review of the architecture. Status: **approved by the user on 2026-12-23**; steps 0 to 5 are done.

## Why

- **Rules sit in the interface crate.** `saga_app::edit`, `session`, `exchange` and `merge` (about 4,000 lines without GPUI) check, save, open, import, export and merge. `saga-cli` cannot use them, so it does part of the same work itself.
- **The two have drifted apart.** Found by reading the code, and confirmed since by a failing test each (step 1, which corrected them):
  1. Gramps copies the preferred researcher into an empty tree without owner, from the command line and the window alike (`CLIManager._post_load_newdb_nongui`, which `ViewManager._post_load_newdb` calls). `saga_cli::grampscli` did it; `saga-app` did not, and `port/notes.md` did not say so.
  2. Gramps gives the ID formats of the preferences to every tree it opens (`DbState.change_database_noclose`, `gramps/gen/dbstate.py`). `saga_app::shell::Workspace::set_tree` did it; `saga-cli` did not.
  3. A new tree named `family.v2` became `family.v2.saga` from the command line and `family.saga` from the window.
- **The exporters need the concrete database**, so a filtered export first copied what the proxies show into memory (`saga_app::exchange::copy_visible`); step 3 removed it.
- **The calculations reached the network** (`ureq` in `saga_calc::tool::wikidata` and `recordimage`; step 4, done), and the reports depended on `saga-gedcom` for the LDS temples alone (step 5, done).

## What does not change in these steps

- `saga-model`, `saga-date` and the inside of `saga-calc`, `saga-db`, `saga-gedcom`, `saga-xml` and `saga-reports` keep following Gramps file by file. No aggregates and no repository per object: Gramps' objects are records linked by handles, and the consistency between them is kept by the use case and its transaction.
- The preferences and the language stay process-wide, as in Gramps.
- `ReadDb` stays in `saga-calc` and `DbGeneric` stays the one class that writes (user's decision, `port/notes.md`, M5).
- A module that ports Gramps rules keeps its header, its Gramps names and its tests when it moves; its ledger lines and notes follow in the same change.
- Moving and changing behaviour are separate commits.

## The target

A new crate, `saga-usecases`, between the interfaces and the rest:

```text
saga-app, saga-cli  →  saga-usecases  →  saga-reports, saga-gedcom, saga-xml, saga-calc, saga-db, saga-model
         └────────→  saga-net  ───────→  saga-calc (the ports it implements)
```

- One public function per user action. It checks the rules, opens the transaction, saves, and returns a result or an error; it shows nothing. The error types that exist (`SaveError`, `OpenError`, `ImportFailure`) stay, with Gramps' texts.
- No GPUI, no `ureq`, `#![forbid(unsafe_code)]`. Files stay read and written directly: a file port would have a single implementation.
- `saga-app` and `saga-cli` may still read through `saga-calc` and `saga-reports`: the rule is on writing.

## Before the first public release

### Step 0: private data in a filtered export (done, 2026-12-23)

An export with "Do not include records marked private" wrote the private parts of the objects it keeps, because `saga_app::exchange::copy_visible` read them with `iter_people` and the other iterators, which Gramps' proxies leave unsanitized (`port/notes.md`, M6, `private.py`: "Kept from Gramps"). It now reads each object by handle, as Gramps' exporters do, and leaves out the references to what the filters hide, and what only that led to, which Gramps writes. What was fixed, the deviation and what stays as in Gramps are in `port/notes.md`, M9; the tests, `crates/saga-usecases/tests/export_privacy_test.rs`, cover each filter in both formats. Step 3 removed the copy and kept these tests passing.

### Step 1: opening and creating a tree (done, 2026-12-23)

What was done is in `port/notes.md`, M9.

1. Create `saga-usecases` with `i18n` (`tr`, `gramps`, and Saga's catalogue `po/fr.po`; the choice of the language stays in `saga_app::i18n`, which re-exports the two functions). `crates/saga-app/tests/i18n_test.rs` scans the sources of `saga-app` for strings: it must scan the new crate too.
2. One failing test for each of the three differences above.
3. `saga_usecases::tree`: the path of a new tree, creation, the checks before opening (missing, locked), and what follows opening (researcher, ID formats, name formats, recent list). The two-step opening of the window stays, `DbGeneric` not being `Send`. A read-only tree is not written to.
4. `saga-cli` and `saga-app` call it; the duplicates go. The path rule kept is the command line's, which loses nothing of the name typed.

Done when the three tests pass, `saga-cli`'s oracle tests are unchanged, and the ledger lines of `gramps/cli/grampscli.py`, `gramps/cli/clidbman.py` and `gramps/gen/dbstate.py` are up to date.

## After the release, one step at a time

Each step is useful alone and can be the last.

### Step 2: saving (done, 2026-12-23)

What was done, and what stayed in `saga-app`, is in `port/notes.md`, M9.

Move `saga_app::edit`, the model part of `merge`, and the transactions of `media_list` (`add_files`, `add_person_files`), `list_view` (`delete_object`) and `record_image` (`attach`). To untangle first: `MediaPaths` (in `document`), `VitalEvent` (in `person_editor`), and `gender_name`, `place_of` and `years` (in `sheet`). Then add a check to `just check` that fails when `saga-app` opens a transaction.

### Step 3: import and export (done, 2026-12-23)

What was done is in `port/notes.md`, M9.

Move `saga_app::exchange`; `saga_cli::arghandler`'s `cl_import` and `cl_export` call it and keep their own messages and exit codes, which the oracle tests compare. The exporters take a `&dyn ReadDb`: `saga-xml` then depends on `saga-calc`, as `saga-gedcom` does, and `ReadDb` gains what they read and it lacks (the name formats, the bookmarks of the other objects). `copy_visible` goes, but not its removal of the references to hidden records and of what only they led to (step 0). Proof: the round-trip oracles, and a filtered export identical before and after.

### Step 4: the network (done, 2026-12-23)

The crate `saga-net` has `WikidataLookup`, `recordimage`'s `fetch` and the downloads of `saga_app::media::remote_media` and `osm_map`; it alone depends on `ureq`. The port `PlaceLookup` and the reading of the answers (`Entity`, `read_manifest`) stay in `saga-calc`; the caches of the images and tiles stay in `saga-app`. No new external dependency. What was done is in `port/notes.md`, M9.

### Step 5: the LDS temples (done, 2026-12-23)

`lds` and `ldsdata` moved from `saga-gedcom` to `saga-calc`, where the rest of `gramps/gen/utils` is; `saga-reports` no longer depends on `saga-gedcom` (`port/notes.md`, M9).

## Leaving Gramps

**Superseded on 2026-12-31**: the user decided that Saga as a whole no longer follows Gramps, not one part at a time (`port/notes.md`, M9; `.claude/rules/porting.md`). What follows is kept for its reasons.

The user's direction (2026-12-23): Saga will differ from Gramps, soon, and must not keep Gramps' errors for the sake of fidelity. Gramps is the starting point and the safety net, not the goal.

Until the port of a part is done, 1:1 stays the method: it says when the part is complete and catches Saga's own mistakes. After that, the part can be **detached**, by a decision of the user:

1. The decision and its reason go to `port/notes.md`; the module's header says "Derived from" instead of "Port of".
2. The oracle's recorded answers stay as regression tests. Where Saga now answers differently, the test names the case and gives Saga's answer: a difference is always chosen, never discovered.
3. From then on the inside may be redesigned, with types that protect their own rules where that helps. Later Gramps versions are read for ideas, no longer followed line by line.

Three kinds of difference, by cost:

- **An error of Gramps**: fix it now. The rules allow it already: a recorded deviation, with a test. `GedcomOptions::gramps()` shows how to keep Gramps' answer for the oracle beside Saga's.
- **An improvement of a behaviour**: after the release, part by part.
- **Another model** (`saga-model`): last, and only for a feature that needs it, since seven of the ten other crates depend on it.

What stays whatever happens: the round trip with Gramps XML without loss, which `docs/cadrage.md` promises; GEDCOM; the AGPL license and the credit to Gramps' authors, a detached module still deriving from their code.

First step: sort the behaviours listed as "Kept from Gramps" in `port/notes.md` (51 entries) into errors to fix, harmless oddities to leave, and choices to discuss. Those that lose, expose or misread data come first. Examples: a Polish date with a Roman month ("3 IV 1820") is not read; `diff_dates` does not see a changed date; a filter saved with `invert="0"` is inverted; `iter_people` of the privacy proxy shows private data.

## Risks

- **Collision with other work.** `claude/improve-reports-59853f` changes `reports.rs`, `reports_view.rs`, `sheet.rs`, `saga_cli::plug`, `saga-chart` and `saga-reports`. Step 1 touches none of them. Steps 2, 3 and 5 wait until it is merged.
- **Untranslated strings.** A string moved out of `saga-app` escapes today's test; step 1 extends it first.
- **Lost history.** Files move with `git mv`, without other changes in the same commit.
- **A layer that only passes calls on.** A use case exists only where there is a rule or a transaction; reading for display goes straight to `saga-calc`.

## Left out

- Splitting `saga_app::shell` (5,597 lines): worth doing piece by piece when a feature touches it, not as a step here.
- Preferences and language passed as parameters.
- Aggregates or a second model beside `saga-model`, before a part is detached.

## Decided by the user, 2026-12-23

1. The crate is named `saga-usecases`.
2. Steps 0 and 1 come before the first public release, the rest after. Step 0, put off at first, was done the same day.
3. A new tree named `family.v2` is the file `family.v2.saga`.
4. A part leaves Gramps as "Leaving Gramps" says, each time by a decision of the user.
