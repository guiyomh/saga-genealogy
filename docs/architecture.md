# Architecture

How Saga's code is organised, and where new code goes. The reasons are in `docs/cadrage.md` (in French) and `port/notes.md`; the way from today's code to the target is `port/plans/usecases.md`.

## The five layers

A layer uses the layers below it, never those above.

| Layer | Question it answers | Crates |
|---|---|---|
| Show | What does the user see? | `saga-app`, `saga-cli` |
| Act | What happens when they ask for it? | `saga-usecases` |
| Know how | How is it computed, read or written? | `saga-calc`, `saga-reports`, `saga-chart`, `saga-gedcom`, `saga-xml`, `saga-net`, `saga-transcribe` |
| Keep | Where is it stored? | `saga-db` |
| Name | What are we talking about? | `saga-model`, `saga-date`, `saga-i18n` |

```mermaid
flowchart TD
    app[saga-app] --> usecases
    cli[saga-cli] --> usecases
    app --> net
    cli --> net
    app & cli --> transcribe[saga-transcribe]
    usecases[saga-usecases] --> gedcom & xml & calc
    net[saga-net] --> calc
    reports[saga-reports] --> calc & chart[saga-chart]
    app --> reports
    cli --> reports
    gedcom[saga-gedcom] --> calc
    xml[saga-xml] --> calc
    calc[saga-calc] --> db
    db[saga-db] --> model
    model[saga-model] --> date
    date[saga-date] --> i18n[saga-i18n]
```

The diagram is the target and leaves out the dependencies that skip a layer.

## The crates

| Crate | What it holds |
|---|---|
| `saga-i18n` | Gramps' translations, and the process-wide language |
| `saga-date` | Dates, calendars, reading and showing dates in each language |
| `saga-model` | Person, family, event, place, source…: records linked by handles |
| `saga-db` | The open tree (`DbGeneric`), transactions, undo, signals, the changes made on another computer (`changes`) and how they go with one's own (`combine`), and its storage: SQLite in a `.saga` file, or memory |
| `saga-calc` | Relationships, names, filters, proxies, merges, tools, preferences, the migrations of the ancestors, the history of the places of a person (`history`), the addresses of the searches on other websites (`websearch`), the records to find and the score (`records`), the versions of Saga that are out (`releases`) |
| `saga-gedcom`, `saga-xml` | Import and export of GEDCOM, GeneWeb and Gramps XML |
| `saga-chart` | Layout and drawing; knows nothing of genealogy |
| `saga-reports` | The content of the reports, and their documents |
| `saga-usecases` | One function per action of the user on a tree. Today: opening and creating one (`tree`), saving and deleting its objects (`edit`, `delete`), adding or changing a person in one go (`person`), telling whose sheets an event is on and taking it off one (`event_sheets`), adding files (`media`, `record_image`), copying them where they go under a name that says what they are (`media_files`) and doing it for those the tree has (`tidy_media_files`), saying what a media is of (`media_names`) and tagging several (`tag_media`), changing its media folder with its files (`media_folder`), taking from someone else's tree (`comparetrees`), one person of it that the browser sends (`received`), or the people and images of a trace (`trace`), adding a record with its image, source and frame in one go (`record_form`), keeping its transcription (`transcription`) and moving those kept with the images (`tidy_transcriptions`), telling which couple a record of a union is about (`union_record`), merging (`merge`), merging, deleting and placing several places at once, and those that look alike (`places`), putting the images the tree has several times in one media (`duplicate_media`), importing into one and exporting it (`exchange`, and `visible` for what a filtered export shows), what a tree keeps beside its objects (`settings`: home person, media path, name formats), the tools that change a tree (`tools`), what writes a tree shared between computers (`shared`: the changes of the others, who hears of the changes made here, the settings taken from the other copy), the short texts these share with the interface (`labels`) and the translation of the strings (`i18n`) |
| `saga-net` | Everything that goes to the network: the Wikidata lookup (`wikidata`), the history of places asked of Wikidata (`history`), the image of a record (`recordimage`), the files of the model that reads records (`large_file`), the images of media at a URL (`remote_media`), OpenStreetMap's tiles (`osm_tiles`), the list of the versions of Saga (`releases`). The only crate that depends on `ureq`. Also a tree shared between computers of the local network, the side that serves it and the side that joins it (`share`), and the door on this computer alone where the browser extension sends a person (`browser`), and the one where `saga mcp` sends the changes of an AI assistant to the Saga that has the tree open (`assistant`) |
| `saga-transcribe` | Reading the handwriting of a record's image with a model on the user's computer, run in a program apart, what its files are and where they are kept, and the comparison of two readings; depends on no other crate |
| `saga-cli` | The command line, and the server with which an AI assistant reads and changes a tree (`mcp`) |
| `saga-app` | The desktop application, the only crate that knows GPUI |

## The ports

A port is a trait that lets one side ignore the other.

| Port | Hides | Implementations |
|---|---|---|
| `saga_db::storage::Storage` | Where a tree is kept | `SqliteStorage`, `MemoryStorage` |
| `saga_calc::dbread::ReadDb` | Whether a tree is whole or filtered, from the calculations, the reports and the exporters | `DbGeneric`, the proxies (private, living, filter…), the view of a filtered export (`saga_usecases::visible::VisibleDb`) |
| `saga_reports::docgen::TextDoc` | The format of a text report | `PdfDoc`, `HtmlDoc`, `AsciiDoc` |
| `saga_db::user::User` | Who is told about the progress | The window, nobody |
| `saga_calc::tool::wikidata::PlaceLookup` | Where places are looked up | `saga_net::wikidata::WikidataLookup`, the tests' own |
| `saga_calc::history::fetch::HistorySource` | Where the history of places is asked | `saga_net::wikidata::WikidataLookup` (`saga_net::history`), the tests' own |

A new port needs two implementations, one of which may be a test's. Otherwise call the code directly.

## An action, from end to end

The user corrects a name and saves:

1. `saga-app` turns the fields into a `Person` and asks to save it.
2. The use case (`saga_usecases::edit::save_person`) checks the rules, opens a transaction and saves.
3. `saga-db` writes the file, keeps what undoing needs, and signals the change.
4. `saga-app` shows the result or the error.

Reading for display needs no use case: a screen asks `saga-calc` or `saga-reports` directly.

## Where new code goes

| The code… | Goes in |
|---|---|
| draws, or reacts to a click | `saga-app` |
| reads arguments or prints to the terminal | `saga-cli` |
| opens, creates or changes a tree | `saga-usecases` |
| computes something from a tree | `saga-calc` |
| reads or writes a file format | the crate of that format |
| goes to the Internet | `saga-net`; reading the answers stays in `saga-calc`, and keeping the files with the caller |
| decides what a report says | `saga-reports` |
| decides how a drawing looks | `saga-chart` |

## Inside saga-app

The sources of `saga-app` are arranged by subject, not by kind: what is changed together is in one folder.

| Folder | What is in it |
|---|---|
| `start/` | Starting Saga: the application, the splash screen, import and export, the About window |
| `shell/` | The main window, which shows the screens and answers their events: its menus, its rail, the welcome screen, what it does of a shared tree |
| `ui/` | What every screen draws with: theme, fonts, icons, menus, date field |
| `person/` | The sheet of a person, their life, the editors of what the sheet shows |
| `family/` | A union: its view, its editor, the order of the families |
| `tree/` | The ancestor tree and the wheel |
| `records/` | The lists of the rail, and the editors of events, sources, repositories, citations and notes |
| `places/` | The list of places, the maps, the migrations |
| `media/` | The media, the document view, the images of the records and the reading of their handwriting |
| `todo/` | The records to find and the tasks: the score, the lists, the notes |
| `tools/` | The Tools section, the duplicates, the merges, the comparison of two trees, the link with the browser |
| `reports/` | The reports, the books, printing |
| `search/` | The search in the tree, and on other sites |
| `sharing/` | A tree shared with other computers |
| `preferences/` | The preferences and their window |

At the root stay `lib.rs`, `main.rs` and what every folder uses: the translation (`i18n.rs`), the errors shown to the user (`failure.rs`), the open tree (`session.rs`), what a screen reads of it (`open_tree.rs`), the preferences kept (`settings.rs`), the work done in the background (`background.rs`) and the callbacks of the database (`callman.rs`).

A subject, or a screen of it when it has several, separates the logic from the drawing:

| File | What it does |
|---|---|
| `model.rs` | Computes what the screen shows, without GPUI, and is tested without a window |
| `model/` | The parts of a large model, one file for each |
| `view.rs` | Keeps the state of the screen, answers the clicks and puts the components together |
| `view/` | The parts of a large view that need its state, one file for each: `impl` blocks of the same view |
| `components/` | Receives data and draws. For large screens only: small functions of one subject stay in one file |

A component that two subjects draw goes in `ui/`, which knows no screen. If it draws the data of one of them, as a link to a person does, it stays in the `components/` of that subject, and the other takes it there; nothing is taken from the view of another screen. `person/sheet/` is the example to follow. A screen does not use the main window: it sends an event, which `shell/` answers, and reads the open tree through the `OpenTree` (`open_tree.rs`) the window gives it.

Two modules never use each other, directly or through others: what both need goes in a module of its own, below them, as `person/card.rs` for the name and the years of a person, or `records/lines.rs` for the line of an event. A module and the parts in the folder of its name (`view.rs` and `view/`) count as one, and so does the main window. The files at the root use no folder.

`just app-check` enforces all this, and `just size-check` keeps the sources of `saga-app` under 1,000 lines.

Older files do not all have these names yet: `*_view.rs` is a view, and the file of the same name without `_view` its model.

## What keeps a tree consistent

Gramps' objects are records: a family names its children and each child names the family, so neither can keep the other right. The use case does, inside one transaction. That is why only one layer may open transactions for the user's actions, besides the importers, the merges and the tools of `saga-calc`, which open their own as in Gramps. `just layers-check` fails when a source of `saga-app` or `saga-cli` opens one, changes an object or writes a setting of the tree.

## Saga and Gramps

The modules of the core were ported from a Gramps file, named in their header, and their tests still compare many of their answers with those of Gramps. Since 2026-12-31 Saga no longer follows Gramps: a behaviour changes when the user wants it to, and the test then expects Saga's answer (`.claude/rules/porting.md`).
