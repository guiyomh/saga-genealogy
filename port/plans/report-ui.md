# The report interface

Stage 8 ported the content of Gramps' reports and charts (`saga-reports`, `saga-chart`) and the command line (`saga-cli -a report`). This plan gives them a screen in `saga-app`. The user chose, on 2026-12-23: a section of the rail, printing through the system's PDF viewer, books later.

## What Gramps does

Gramps opens a report from the Reports menu: a dialog per report (`gramps/gui/plug/report/_reportdialog.py`, `ReportDialog`; `_docreportdialog.py`, `_textreportdialog.py`, `_drawreportdialog.py`, `_graphvizreportdialog.py`) with a tab per menu category, the widgets of the menu options (`gramps/gui/plug/_guioptions.py`, one class per option type), the style sheet and its editor (`_styleeditor.py`), the paper (`_papermenu.py`), the output format and file (`_fileentry.py`); OK writes the file and may open it with the default viewer. The last options of each report are saved in `report_options.xml` (`gramps/gen/plug/report/_options.py`, ported and verified in M8). There is no preview. Books have their own dialog (`_bookdialog.py`).

## What Saga shows

- **Section "Reports"** in the rail, between Search and Tools. Its list groups the reports `PluginData::implemented` accepts as Gramps' Reports menu groups them (Graphical, Text, then Books when they come), each with its Gramps name and description, as the Tools section does.
- **Report screen**, beside the list: a column of options on the left, the preview in the middle, a bar above it with the paper, the orientation, the number of sheets of a chart, Print and Export.
- **Options** built from the report's `Menu`, a widget per option type as `_guioptions.py` has a class per type: Boolean → switch; Number → numeric field; EnumeratedList → drop-down; String and Text → fields; Person and PersonList → the app's person picker (the active person by default, as Gramps); Family → the family picker; Filter → the filters of the tree; Color → swatch; Note, Media, PlaceList, SurnameColor → their pickers. Each menu category is a collapsible group. Saga's chart style options (theme, box shape, branch shape, growth) are thumbnails to click. The options are read from and saved to `report_options.xml` through `OptionHandler`; "Reset" gives the defaults.
- **Preview**: the pages `saga-chart` lays out for the PDF, drawn in the app, so what is seen is what is exported. A chart can be zoomed and moved; a click on a person's box makes them the centre person (the scene keeps an id per person); a chart over several sheets shows its cut lines and overlaps. A text report shows its pages one under the other. The preview is made again after a short pause once an option changes; as the database is read on the window's thread, a large report is made one step at a time with its progress shown, as the tools are, and its last preview stays until the new one is ready.
- **Export**: the formats the report has (PDF, SVG, HTML, plain text, CSV for the tabular ones), a file chosen in the system's save dialog, as Gramps' `_fileentry.py`.
- **Print**: GPUI cannot print; Saga writes the PDF to a temporary file and opens it with the system's viewer (Preview on macOS), from which the user prints. Since 2026-12-24, at the user's request, the print dialog of macOS opens on that file instead (`saga_app::reports::printing`).
- **Entry points**: "Reports about this person" on the person sheet and "Print this tree" in the Tree view open the report screen with that person chosen.

## Not in this plan

Books (`_bookdialog.py`: an editor to compose, reorder and set each item) come in a later batch. The style sheet editor (`_styleeditor.py`) is left out: reports use their default styles, Saga's.

## Steps

The plan is done: steps 1 to 3, 5 and 6 (`port/notes.md`, M8, "Report interface, steps 1 and 2", "step 3", "step 5" and "step 6"); step 4 was dropped. The books came after, with batch 14 of `port/plans/etape-8.md` (`port/notes.md`, M8, "the book editor").

1. `saga-app` depends on `saga-reports` and `saga-chart`, and switches its fonts to `saga-chart`'s copy (`port/plans/etape-8.md`, question 3). The Reports section and its list (`reports.rs`, the model without GPUI; `reports_view.rs`).
2. The options column: a widget per option type, read from and saved to `report_options.xml`, Reset.
3. Export: format, paper, file; the report run as `saga-cli` runs it, with its warnings shown.
   - The user's requirements (2026-12-23): for every chart (trees, graphs, fan chart, timeline, statistics, calendar), choose the paper (A4 or A3) and a mosaic of sheets (1×2, 2×2, 2×3, 3×3…), the sheets glued into one poster; the chart fills the whole mosaic, never small in the middle of the sheets; a preview shows the mosaic before the export.
   - Decision (the user, 2026-12-23): Saga suggests the mosaics the chart fills best, each with its fill percentage (the chart enlarged as much as the mosaic allows, never distorted, the sheets turned to portrait or landscape to fit), and the preview shows the chosen one; the user picks among them or sets one by hand.
   - The export runs in the background, the window stays usable.
   - Done: the mosaic applies to the reports drawn as one chart (the trees, the fan chart, the graphs); the calendar, statistics and timeline are already cut into one page per month, chart or period, and choose their paper and orientation.
4. ~~The preview: the laid-out pages drawn in GPUI, zoom and pan, the click on a person, the sheets of a tiled chart; made again after a pause, step by step.~~ Dropped (the user, 2026-12-23): tried beside the options, the full preview was blurry when zoomed and took room from the options column; the preview of the chosen mosaic in the export card (step 3) stays, and the exported file opens in the system's viewer.
5. Print through the system's viewer; the entry points from the person sheet and the Tree view.
6. Tests (`crates/saga-app/tests/`), `port/notes.md` (M8), the ledger lines of `gramps/gui/plug/report/` (D-numbers of the screens), then a check in the app on a copy of the user's tree.
