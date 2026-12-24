# Stage 8: reports and charts

Status: approved by the user on 2026-12-22, with the proposed answers to the eleven questions below (recorded in `port/notes.md`, M8). Batch 1 done (the report framework; `GVDoc` moved to batch 7 with the graphs, as charts are Saga's own). Batch 2 done (`saga-chart`, with `krilla` and `rustybuzz` approved). Batch 3 done (the ancestor tree, `libsubstkeyword`, `-a report` in PDF and SVG). Batch 4 done (tiling with overlap, assembly marks and plan, used by the ancestor tree where Gramps prints several pages). Batch 5 done (the descendant trees, the hourglass graph with `GVDoc`, the Hebrew and Arabic fallback fonts). Batch 6 done (the fan chart, the Éventail theme, Inter as Poppins' fallback). Batch 7 done (the relationship graph and family lines, Saga's layered graph layout, photographs in nodes). Batch 8 done (the statistics charts, the timeline, the calendar and `libholiday`). Batch 9 done (the Médaillons, Arbre vivant and Registre themes, portraits, black and white). Batch 10 done (the plain-text and HTML documents ported 1:1 with oracles, the PDF text document as Saga's own typesetting, replaying recorded calls; the text formats reach the command line with the text reports, batch 11). Batches 11 and 12 done (see "Where stage 8 stands" below).

## Where stage 8 stands

Written for a session that picks the work up from `main`. Details and deviations are in `port/notes.md`, M8; the state of each unit is its ledger line.

- **Batches 1 to 10 done.**
- **Batch 11, done:**
  - the text reports' frame, `saga_reports::textreport`: `write_document` builds the plain text, HTML or PDF document; each report has a `write_report(database, menu, name_formats, doc)`;
  - their oracle: `port/tools/oracle/textreport_lib.py` and `compare_text_runs` in `crates/saga-reports/tests/common/mod.rs`, which compare the `TextDoc` calls and the plain text with Gramps', exactly;
  - `-a report` for text reports in `txt`, `html` and `pdf`, with plain text's `linechars` option;
  - the registrations of `textplugins.gpr.py` in `saga_reports::registry`;
  - the shared libraries: `libnarrate.py`, `_bibliography.py`, `endnotes.py`, `plugins/cite/` (`cite.gpr.py`, `legacy.py`);
  - the reports `numberofancestorsreport`, `descendreport`, `endoflinereport` and `kinshipreport`;
  - the tests no longer read the user's preferences (the `test-home` feature of `saga-calc`).
- **Batch 11, done in full (11b):** `ancestorreport`, `detancestralreport` and `detdescendantreport`, each with its oracle fixture; the two detailed reports' oracles also compare their menus with Gramps'.
  - To harmonise in batch 13: `detancestralreport` takes its image paths and warnings from its caller (`MediaFiles`) and warns on the standard error; `detdescendantreport` takes a `FileEnv` (`write_report_in`), has its own `media_path_full` on a `ReadDb` and leaves a missing photograph out without a warning. One `media_path_full` on a `ReadDb` in `report::utils`, used by both, with Gramps' warning.
- **Batch 12a, done:** the tabular documents `tabbeddoc` and `csvtab` (`saga_reports::tabbed`; `odstab` is `later`, question 10), `librecords`, and the text reports `summary`, `notelinkreport`, `recordsreport`, `placereport`, `familygroup`, `indivcomplete`, `tagreport` and `birthdayreport`, each with its oracle fixture, most comparing their menus and styles with Gramps' too; all reach `-a report`.
  - `MediaFiles` now lives in `report::utils`, used by `detancestralreport`, `summary` and `indivcomplete`; `detdescendantreport` still has its own lookup (batch 13).
  - The LDS temples come from `saga_calc::lds`; `saga-reports` depended on `saga-gedcom` for them until step 5 of `port/plans/usecases.md`.
  - The `tagreport` and `birthdayreport` fixtures run under the oracle venv (PyICU), as `tagreport` sorts tags by ICU collation.
- **Batch 12b, done:** books (`saga_reports::report::book`, port of `_book.py`, compared with Gramps on synthetic `books.xml` files, their style sheet and two books made as `cl_book` makes them), `-a book` in PDF (`saga_cli::plug::cl_book`), the book items `simplebooktitle`, `custombooktext`, `tableofcontents` and `alphabeticalindex` with their oracles, the table of contents and alphabetical index of the PDF document (cairodoc's two passes, page numbers derived from Gramps' code: the oracle has no cairo), and `reports_test.py` as `crates/saga-cli/tests/reports_test.rs`.
  - Books hold text reports only: a drawn report stops the book, as Saga's charts are not a `DrawDoc`. Books are written in PDF only.
  - Not ported until Saga makes them: the web reports and the GeneWeb, Gramps package, vCalendar and vCard exports of `reports_test.py`.
- **Batch 13, done:** the base classes `basedoc`, `drawdoc`, `_reportbase` and `_constants` verified (`crates/saga-reports/tests/report_base.rs`; `string_multiline_width` now cuts lines as Python's `splitlines`); the menus of every report compared with Gramps' (`port/tools/oracle/menus_fixture.py`, `crates/saga-reports/tests/menus_oracle.rs`), which brings the 11 menu option units to `verified`; the Detailed Descendant report reads its media through `MediaFiles` and warns of a missing photograph; `detdescendantreport.json` down to 3.2 MB. Italic in the PDF documents, with Inter Italic embedded (user's OK, 2026-12-23); the three cairo units stay `partial` for the font face tag and PostScript.
- **The report interface, done** (`port/plans/report-ui.md`, `port/notes.md`, M8, "Report interface"): the Reports section of the rail, the options of each report, the export card (format, A4 or A3, the mosaic of sheets of a chart with its preview), printing through the system's PDF viewer, the ways in from the person sheet and the Tree view, and a check of every report on a copy of a real tree. Step 4, a full preview beside the options, was tried and dropped (the user, 2026-12-23).
- **Batch 14, done:** the book editor in the Reports section of `saga-app` (`_bookdialog.py`), and the links of the PDF documents (`port/notes.md`, M8, "Batch 14").
- **M8 is closed (2026-12-24):** the three cairo units (`libcairodoc.py`, `cairodoc.py`, `cairobackend.py`) are `verified`, without the font face tag and PostScript, which the user decided to leave out; the book editor and the themes of the books are done (`port/notes.md`, M8, batch 14).

### The plan to finish M8 (approved by the user, 2026-12-22)

- **11b**, the end of batch 11: `ancestorreport` first, by the coordinating session, then `detancestralreport` and `detdescendantreport` by two subagents in their own worktrees; the shared files (`registry.rs`, `saga-cli/src/plug.rs`, the justfile, the ledger) are merged by the coordinating session.
- **12a**, the text reports that stand alone: `tabbeddoc` and `csvtab`, `librecords` with `recordsreport`, `summary`, `tagreport`, `notelinkreport`, `placereport`, `birthdayreport`, `familygroup`, `indivcomplete`; at most two subagents building at once. `odstab.py` goes to `later` (question 10).
- **12b**, books: `_book.py`, `-a book`, `alphabeticalindex`, `tableofcontents`, `simplebooktitle`, `custombooktext`, the table of contents and index of PDF documents, and `reports_test.py` against `saga-cli`.
- **13**, comparisons: an oracle fixture of every report's menu (name, label, help, default, kind) brings the `ported` menu options to `verified` and closes "the menus of the text reports not compared"; `basedoc`, `drawdoc`, `_reportbase` and `_constants` compared; the three partial cairo units settled or their reason recorded.
- **Then** a proposal of the report interface in `saga-app`, discussed with the user before it is built.

### Open points

- **PDF text documents** (`docgen::pdfdoc`):
  - no font face tag, no clickable links (italic since batch 13, the table of contents and alphabetical index since batch 12b);
  - a right-to-left word followed by punctuation shows the punctuation on the wrong side.
- **Missing glyphs:** the chart and PDF fonts have no CJK glyphs (Chinese, Japanese and Korean), so such names still show missing glyphs; adding a font needs the user's OK and a licence check.
- **The `css` option:** Gramps' `parse_options` reads `css` before it applies the command line's options, so `css=` given on the command line links no style sheet; Saga keeps this.
- **Not compared with Gramps:** private citations, sources and notes, which the example tree lacks. The menus of every report's options class are compared since batch 13 (`crates/saga-reports/tests/menus_oracle.rs`).

Work plan of milestone M8 (`port/ledger.md`): Gramps' text reports, drawn reports and graphs. Text reports keep Gramps' content and get a modern layout. Charts are Saga's own (user's decision, 2026-12-22, to be recorded in `docs/cadrage.md`, "Les rapports", and `port/notes.md`, M8, "Charts are Saga's own"; until the main session commits it, this plan is the reference): Saga lays out and draws its trees and graphs itself, in the app's style (Poppins and Inter, fir green `#0f6a62`), with no Graphviz, no `.dot` and no `.dot` export. From Gramps comes only what a chart shows: which people, which links, which information in each box, and the options that choose them (`gramps/plugins/drawreport/`, `gramps/plugins/graph/`). The user chooses the shape of the branches and of the person boxes, and can print a large chart over many A4 or A3 sheets, with an overlap and assembly marks, to paste into one big tree.

Done when every M8 unit is `verified`, `n/a` with its reason, or moved with a recorded decision; every deviation is in `port/notes.md`, M8; `saga-cli -a report` produces every report and chart as Gramps names them; and `just check` passes. The interface for reports (choosing a report, its options, a preview, printing) is not in this plan: it comes in a later batch of `saga-app`, coordinated with the main session, once the stage 7 screens are merged. It has since been made: `port/plans/report-ui.md`.

## Constraints

- `crates/saga-app` is not touched (the stage 7 screens session works there). The fonts the charts need are copied into the new chart crate; `saga-app` switches to them in the interface batch.
- No personal data: fixtures come from `example.gramps`, Gramps' test files and synthetic trees, never `private/`.
- Every new dependency is asked for first, with its licence checked against `deny.toml`.
- Batches are committed only on the user's OK, never pushed, never merged into `main` here.

## Crates

Two new core crates, both `#![forbid(unsafe_code)]`, workspace fields and lints, no user interface framework.

| Crate | Role | Depends on |
|---|---|---|
| `saga-chart` | A drawing library that knows nothing of genealogy: fonts and text measurement, a vector scene, the layout algorithms (tidy trees, layered graphs, polar fans, grids), the style model (branch and box shapes, themes), pages and paper, tiling and assembly marks, and the SVG and PDF writers | the PDF and shaping dependencies of question 2 |
| `saga-reports` | Gramps' report framework and every report's content: options (`gen/plug/menu`), report base, style sheets, the `TextDoc` and `DrawDoc` interfaces, the libraries (`libnarrate`, `librecurse`, `libsubstkeyword`, `librecords`, `libholiday`), the text reports, the selection and content of the drawn reports and graphs, which it hands to `saga-chart` as a chart model; and the text document writers (plain text, HTML, PDF through `saga-chart`'s pages and fonts) | `saga-calc`, `saga-db`, `saga-model`, `saga-date`, `saga-i18n`, `saga-chart` |

`saga-cli` gains `-a report` and `-a book` (`gramps/cli/plug/__init__.py`, `cl_report` and `cl_book`, which `crates/saga-cli/src/arghandler.rs` refuses today with empty lists), so every report and chart can be printed from the command line and tested end to end.

Inside `saga-chart`:

- `text`: the embedded fonts (Inter, Poppins Medium and SemiBold, SIL OFL 1.1), shaping and measurement of a line, line breaking into a box of a given width, fitting text to a width (the fan chart's shrinking text). The same shaped glyphs are used for layout and for output, so what is measured is what is printed.
- `scene`: a page-independent vector scene in millimetres: paths (lines, Bézier curves, arcs), shapes, text runs, images (portraits), groups with a stable id per person and link (for the interface's hit testing later).
- `layout`: one module per algorithm (below). Input: an abstract chart (nodes with their text lines, size class, gender and role; edges with their kind); output: positions and routed edges.
- `style`: themes, branch shapes, box shapes, colours, line styles.
- `page`: paper sizes (Gramps' `papersizes.xml` list, `gramps/gen/plug/report/_paper.py`), margins, orientation, a single page, a poster of any size, and tiling.
- `svg` and `pdf`: the two writers of a scene, page by page.

## The M8 ledger lines

82 lines are `todo` at M8. Each is either ported 1:1 (content, options, text), or replaced by Saga's chart engine (recorded as a deviation). Proposed classification:

### Ported 1:1

| Units | What is ported | Batch |
|---|---|---|
| `gen/plug/menu/` (19): `_boolean.py`, `_booleanlist.py`, `_color.py`, `_destination.py`, `_enumeratedlist.py`, `_family.py`, `_filter.py`, `_media.py`, `_menu.py`, `_note.py`, `_number.py`, `_option.py`, `_person.py`, `_personlist.py`, `_placelist.py`, `_string.py`, `_style.py`, `_surnamecolor.py`, `_text.py` | The option types as data: name, label, help, default, allowed values, and their value as the command line parses and prints it. No widgets | 1 |
| `gen/plug/report/` (9): `_constants.py`, `_options.py`, `_paper.py`, `_reportbase.py`, `stdoptions.py`, `utils.py`, `_bibliography.py`, `endnotes.py`, `_book.py` | The report base, its options handler and the options every report shares (name format, living people, privacy, translation, date format, place format), the paper list, the helpers (`place_name`, `get_person_mark`…), bibliography and endnotes; books (`books.xml`) last | 1, 12 |
| `gen/plug/docgen/` (9): `basedoc.py`, `stylesheet.py`, `paragraphstyle.py`, `fontstyle.py`, `tablestyle.py`, `graphicstyle.py`, `paperstyle.py`, `textdoc.py`, `drawdoc.py` | The style model and the style sheet file (`report_styles.xml`), the `TextDoc` and `DrawDoc` interfaces as traits. Each report's default styles keep Gramps' names; their default values are Saga's (Inter and Poppins, fir green), a deviation recorded once | 1 |
| `plugins/lib/` (5): `libsubstkeyword.py`, `librecurse.py`, `libnarrate.py`, `librecords.py`, `libholiday.py` | Box text with its keywords (`$n`, `$b`…), the ancestor and descendant walks, the narrative sentences in each language, the records, the holidays (`holidays.xml`) | 3, 5, 11, 12, 8 |
| `plugins/textreport/` (20): `ancestorreport.py`, `descendreport.py`, `detancestralreport.py`, `detdescendantreport.py`, `endoflinereport.py`, `numberofancestorsreport.py`, `kinshipreport.py`, `familygroup.py`, `indivcomplete.py`, `placereport.py`, `recordsreport.py`, `summary.py`, `tagreport.py`, `notelinkreport.py`, `birthdayreport.py`, `alphabeticalindex.py`, `tableofcontents.py`, `simplebooktitle.py`, `custombooktext.py`, `textplugins.gpr.py` | Content, options and the order of `TextDoc` calls, exactly; the registry (names, ids, categories, descriptions) | 11, 12 |
| `plugins/cite/` (2): `cite.gpr.py`, `legacy.py` | The citation formatter of bibliographies and endnotes | 11 |
| `gen/utils/docgen/` (3): `tabbeddoc.py`, `csvtab.py`, `odstab.py` | Tabular documents: the interface and CSV in M8; ODS see question 10 | 12 |
| `plugins/drawreport/drawplugins.gpr.py`, `plugins/graph/graphplugins.gpr.py` | The registries: names, ids, categories, descriptions, so `-a report -p name=…` takes Gramps' names | 3 |

### Content ported, drawing replaced by Saga's chart engine

For these, the selection of people and links, the text of each box, the colours chosen by option and every option are ported 1:1 and compared with Gramps; the layout, the shapes and the output are Saga's. Each line becomes `verified` with the deviation "layout and drawing are Saga's (`port/notes.md`, M8)".

| Unit | Gramps draws it with | Saga's layout |
|---|---|---|
| `drawreport/ancestortree.py` | `libtreebase.py` on a `DrawDoc` | Tidy tree, ancestors |
| `drawreport/descendtree.py` (descendant chart and family descendant chart) | `libtreebase.py` | Tidy tree of couple blocks |
| `drawreport/fanchart.py` | `DrawDoc` paths and rotated text | Polar layout |
| `drawreport/statisticschart.py` | `DrawDoc` bars and pies | Bar and pie charts |
| `drawreport/timeline.py` | `DrawDoc` lines | Time axis with lanes |
| `drawreport/calendarreport.py` | `DrawDoc` grid | Month grids |
| `graph/gvrelgraph.py` (relationship graph) | Graphviz | Layered graph |
| `graph/gvhourglass.py` (hourglass graph) | Graphviz | Two tidy trees around one person |
| `graph/gvfamilylines.py` (family lines) | Graphviz | Layered graph |

### Replaced entirely

| Unit | Proposed status | Reason |
|---|---|---|
| `gen/plug/docgen/graphdoc.py` | `verified`, partial port | `GVDoc` (`add_node`, `add_link`, `add_comment`, `start_subgraph`, `end_subgraph`) is kept as the contract between the graph reports and `saga-chart`, so the graphs' content is compared call for call with Gramps. `GVDocBase` and its Graphviz writers (`.dot`, `gvpdf`, `gvsvg`, `gspdf`…) are not ported. Its options `font_family`, `font_size`, `rank_dir`, `h_pages`, `v_pages`, `page_dir`, `note`, `noteloc`, `notesize` map onto Saga's (orientation, tiling, title note); `spline`, `node_ports`, `ratio`, `dpi`, `nodesep`, `ranksep` are Graphviz's and are accepted and ignored (question 5) |
| `plugins/lib/libtreebase.py` | `n/a` | Gramps' box and line layout and page splitting for the tree charts; replaced by `saga-chart`'s layout and tiling. Its options (`scale_tree`, `resize_page`, `inc_blank`, `shadowscale`, `compress_tree`, `fill_out`) map onto Saga's where they mean something (question 5) |
| `gen/plug/docgen/fontscale.py` | `n/a` | Approximate string widths from tables of a few fonts; Saga measures with the real font |
| `gen/plug/docgen/treedoc.py` | `n/a` | LaTeX `genealogytree` output for tree reports; no report of Gramps 6.0.8 uses it (`CATEGORY_TREE` has no plugin in core) |

### `later` units this plan touches

| Unit | Proposal |
|---|---|
| `gen/plug/_options.py` | M8, batch 1: the `Options` and `OptionHandler` base of report options (saving options in `report_options.xml`, the command line's option list) |
| `gen/plug/docbackend/docbackend.py` | M8, batch 10: escaping and the styled-text tags the text writers need |
| `plugins/docgen/asciidoc.py` | M8, batch 10: plain text output, ported 1:1; it is also the oracle's byte-for-byte check of text reports |
| `plugins/docgen/htmldoc.py` | M8, batch 10: HTML output with Saga's style sheet (structure kept, look Saga's) |
| `plugins/docgen/svgdrawdoc.py`, `cairodoc.py`, `gtkprint.py`, `plugins/lib/libcairodoc.py`, `gen/plug/docbackend/cairobackend.py` | `n/a`: SVG, PDF and printing are `saga-chart`'s writers (PDF and SVG) and, later, the interface's printing |
| `plugins/docgen/odfdoc.py`, `rtfdoc.py`, `latexdoc.py` | Stay `later` (question 4) |

## Layout algorithms

Every chart is laid out in two steps: `saga-reports` builds an abstract chart (who, which text, which links) from the ported Gramps report; `saga-chart` measures each box with the real fonts, then lays out. Generations are always aligned (one rank per generation), and a couple is always kept together.

- **Ancestor tree** (`ancestortree.py`). A tidy tree (Walker's algorithm in Buchheim, Jünger and Leipert's linear form) on the ancestors, growing right (generations as columns) or up (root at the bottom), with variable box sizes per generation. Gramps' `compress_tree` maps onto the tidy layout (no space kept for missing ancestors); without it, a fixed-slot layout keeps every position of the generation (the classic pedigree, where the `2^n` grid is visible), as Gramps' `fill_out` and Saga's tree view do. Siblings (`inc_siblings`) and the marriage line (`inc_marr`) are extra boxes beside their person.
- **Descendant tree** (`descendtree.py`). The tree's nodes are couple blocks: a person with their spouses in order (`maxspouse`), each spouse's children hanging from the link between the two. Reingold–Tilford contours separate subtrees, with variable widths; a parent block is centred above its children. The family descendant chart adds the parents above (`show_parents`).
- **Hourglass** (`gvhourglass.py`). Two tidy trees from the centre person: the ancestors up (couples side by side, as Gramps' family nodes join them), the descendants down, sharing one axis.
- **Fan chart** (`fanchart.py`). Polar layout: generation `g` is a ring, each ancestor a wedge of `360/2^g` degrees of the chosen sweep (Gramps' `circle`: full circle, half circle, quarter circle, and their variants), text radial or circular (`radial`), shrunk to fit as Gramps' `get_optimized_font_size` does with real metrics; empty wedges drawn or not (`draw_empty`), background by generation or by gender (`background`).
- **Relationship graph and family lines** (`gvrelgraph.py`, `gvfamilylines.py`). A layered (Sugiyama) layout of the graph of person nodes and family nodes that the report emits through `GVDoc`: ranks from generations (the longest path from the oldest generation, then raised to keep a spouse on their partner's rank), dummy nodes for links over several ranks, crossing reduction (barycentre sweeps with transposition), coordinates by Brandes and Köpf, then edges routed in the gaps between ranks in the chosen branch shape. Each couple and its family node form one block that the ordering moves together. Gramps' subgraphs (`usesubgraphs`) become those blocks; pedigree collapse (a person reached by two paths) stays one node with several links, as in Gramps.
- **Statistics chart, timeline, calendar.** Bar charts and pie charts on a grid; a time axis with one lane per person, packed so lifespans do not overlap; month grids. Their content (`statisticschart.py`'s counts, `timeline.py`'s spans, `calendarreport.py`'s day texts with `libholiday.py`) is compared with Gramps.

Pedigree collapse in the tree charts: Gramps draws the same ancestor again in each place; Saga keeps that selection (1:1) and adds a small reference to the first box ("see 12"), a Saga addition (question 7).

Every layout is tested on properties, beside the snapshots: no two boxes overlap; each generation on one rank; a parent centred over their children within a tolerance; couples adjacent; on sample graphs, the number of edge crossings under a recorded bound.

## Style model

A chart is drawn with a theme. A theme names:

- **Branch shape**, for the lines between generations: straight (direct diagonal), elbow (right angles, through a bar shared by siblings), rounded elbow (elbow with rounded corners), curved (cubic Bézier S-curve), organic (tapering branches, thicker near the root, for the "living tree" style).
- **Person box shape**: rectangle, rounded rectangle, pill, medallion (circle or ellipse, with the portrait when the report shows images), leaf (a leaf outline with the text inside or below), text only (no frame), card (portrait at the side, as Gramps' `imageonside`).
- **Leaves and ornaments**: none, leaves along the branches, a trunk under the root person; a title cartouche; a page border (Gramps' `inc_border`).
- **Colours**: by gender and alive status (Gramps' `colormales`, `colorfemales`, `colorunknown`, `colorfamilies` options, defaulting to Saga's palette), by lineage (paternal, maternal), by generation (a gradient, as the fan chart's `background`), by surname (`surnamecolors` of family lines); line style by relationship (birth solid, other dashed, as Gramps).
- **Typography**: Poppins for names and titles, Inter for dates and places; sizes per generation.

Themes proposed (the survey):

| Theme | Boxes | Branches | Look |
|---|---|---|---|
| Classique Saga (default) | Rounded rectangles, coloured left edge by gender | Rounded elbow | The app's look: white boxes, fir green lines, Poppins names |
| Moderne | Text only | Straight, thin | Minimal, much white space, for very large trees |
| Médaillons | Circles with portrait or initials | Curved | Heritage look, for family photos |
| Arbre vivant | Leaves | Organic, with a trunk | The decorative wall tree to frame |
| Registre | Rectangles, double rule | Elbow | Sober, close to a notary's chart; good in black and white |
| Éventail | Wedges | none | Fan charts: by generation or by lineage colour |

Every theme works in colour and in black and white (a print setting that drops fills and keeps line styles).

## Output

- **SVG**: written by hand (no dependency), with stable ids per person and link, numbers written with fixed precision so output is deterministic; text as `<text>` naming the fonts, or as outlines (a setting, so the file looks the same on a machine without Inter and Poppins).
- **PDF**: through a PDF library (question 2), fonts embedded as subsets, vector throughout, one page per sheet or one poster page.
- Not in M8: PNG (can come with the interface, which already has `resvg`), Graphviz `.dot` (decision: never).

## Large prints: tiling and assembly marks

The chart has a natural size (its layout at the chosen scale). The user prints it either on one page (fitted, as Gramps' `scale_tree`), on one poster page of any size (A0, A1, a roll width, for a print shop), or tiled over sheets:

- **Input**: paper (A4, A3, Letter… from Gramps' list), orientation (or automatic: the one that needs fewer sheets), the printer's margin (default 10 mm), the overlap (default 15 mm), and either a scale or a target grid (columns × rows, which Gramps' `h_pages` and `v_pages` also set).
- **Grid**: the printable area of a sheet is the paper minus the margins; tiles step by that area minus the overlap. Tiles that would be empty are skipped and marked as such on the plan (as Gramps' `inc_blank` option, off by default).
- **Marks on each sheet**: crop marks at the four corners of the part to keep (where to cut); the overlap strip lightly tinted on the sides that go under the neighbour, with "glue here" and an arrow toward it; alignment crosses at the middle of each overlap edge, to lay sheets exactly; the tile label (row letter, column number: "B3") in a corner; a thumbnail of the whole grid with this sheet highlighted.
- **Assembly plan**: an extra first page with the whole chart reduced, the grid and the labels, and the order to glue (left to right, then top to bottom).
- Cuts are not moved to avoid boxes: with an overlap larger than a box's height, every box is whole on at least one sheet (checked by a test for each theme's box sizes).

## Text reports

The content and the sequence of `TextDoc` calls are Gramps' exactly; the look is Saga's: Saga's default style sheet (fonts, sizes, fir green headings, spacing), the same style names, so a user style sheet from Gramps still applies. Outputs: plain text (1:1 port of `asciidoc.py`), HTML (Saga's style), PDF (Saga's typesetting through `saga-chart`'s pages and fonts: paragraphs with line breaking, tables, page breaks, headers and page numbers, table of contents and index for books).

## The oracle

Gramps itself, headless, as in stages 3 to 6, with new scripts in `port/tools/oracle/` that write JSON into `crates/saga-reports/tests/data/`, regenerated by `just oracle`:

- **`report_fixture.py`** runs each report through Gramps' report framework (`gramps/gen/plug/report`, as `cli/plug` does) with fixed options on `example.gramps` and on synthetic trees, against recording documents: a `TextDoc` that logs every call (`start_paragraph(style)`, `write_text(text, mark)`, `start_table`, `start_cell(span)`, `page_break`…), a `GVDoc` that logs every node, link and subgraph with its label and attributes, and, for the drawn reports, the content before drawing: the boxes of `libtreebase`'s canvas (level, text lines, style) and their lines for the tree charts, the wedges (generation, index, text, colour) for the fan chart, the data of the statistics, timeline and calendar reports. Saga's tests run the same reports against the same recording documents and compare exactly. Pixels are never compared.
- **Plain text**: each text report with Gramps' `off=txt` and Saga's `asciidoc` port, compared byte for byte.
- **Option sets**: for each report, its defaults, then each option changed alone, then a few combinations; the person options take a fixed list of Gramps IDs of `example.gramps`.
- **Synthetic trees** (`port/tools/synthetic-tree.py` and small hand-made `.gramps` files under `port/tools/oracle/`): pedigree collapse (cousins who marry), several marriages, adoption and other child relations, missing parents, 12 generations, wide families, long names, names in Hebrew and Arabic (shaping and right-to-left).
- Gramps' own `gramps/plugins/test/reports_test.py` (it runs reports from the command line and checks the output files exist) is ported under its name against `saga-cli`.
- **Drawing**: snapshot tests of Saga's SVG (golden files under `crates/saga-chart/tests/snapshots/`, regenerated with `SAGA_UPDATE_SNAPSHOTS=1`, no new dependency), the layout property tests above, and structural checks of the PDF (page count and size, fonts embedded). `just chart-gallery` writes every chart in every theme to `target/chart-gallery/` as SVG and PDF for review by eye.

## Batches

Charts come early, as the priority. Each batch ends with its tests and fixtures passing, its ledger lines updated, its deviations in `port/notes.md`, M8, `just check` green, and a commit proposed to the user.

1. **Report framework, the minimum.** `crates/saga-reports`: the menu options (`gen/plug/menu/`), `gen/plug/_options.py`, `gen/plug/report/` (`_constants`, `_options`, `_paper`, `_reportbase`, `stdoptions`, `utils`), the style model (`basedoc`, `stylesheet`, paragraph, font, table, graphic and paper styles), the `TextDoc`, `DrawDoc` and `GVDoc` traits, the recording documents; `report_fixture.py` with its first options fixture.
2. **Drawing foundations.** `crates/saga-chart`: fonts and shaping, scene, SVG and PDF writers, paper sizes, the style model and the Classique Saga and Moderne themes, the snapshot test harness, `just chart-gallery`.
3. **Ancestor tree.** `ancestortree.py` and `libsubstkeyword.py` (box text, display formats, replacement list), the tidy and fixed-slot layouts, straight, elbow, rounded elbow and curved branches, rectangle, rounded and text-only boxes; `-a report` in `saga-cli` with the two registries; single page and poster output.
4. **Tiling and assembly.** Tiles, overlap, crop marks, glue strips, alignment crosses, labels, thumbnail, assembly plan; tests on every paper and orientation.
5. **Descendant tree and hourglass.** `descendtree.py` (both charts), `gvhourglass.py`, `librecurse.py` where they use it; couple blocks.
6. **Fan chart.** `fanchart.py`: every sweep, radial and circular text, backgrounds; the Éventail theme.
7. **Relationship graph and family lines.** `gvrelgraph.py`, `gvfamilylines.py`, `graphdoc.py`'s `GVDoc`; the layered layout; images in nodes; surname colours.
8. **Statistics chart, timeline, calendar.** `statisticschart.py`, `timeline.py`, `calendarreport.py`, `libholiday.py`.
9. **Styles.** Médaillons, Arbre vivant (organic branches, leaves, trunk), Registre; portraits; black and white printing.
10. **Text outputs.** `docbackend.py`, `asciidoc.py` (1:1), HTML, PDF typesetting of a `TextDoc`.
11. **Text reports, the genealogies.** `ancestorreport`, `descendreport`, `detancestralreport`, `detdescendantreport` (with `libnarrate.py`), `endoflinereport`, `numberofancestorsreport`, `kinshipreport`, `_bibliography.py`, `endnotes.py`, `plugins/cite/`.
12. **Text reports, the rest, and books.** `familygroup`, `indivcomplete`, `placereport`, `recordsreport` (with `librecords.py`), `summary`, `tagreport`, `notelinkreport`, `birthdayreport`, `alphabeticalindex`, `tableofcontents`, `simplebooktitle`, `custombooktext`, `_book.py` and `-a book`, `tabbeddoc.py` and `csvtab.py`; `reports_test.py`.

The interface (a report screen, options, preview in the app, printing) is a later batch of `saga-app`, after stage 7's screens are merged; `saga-chart`'s scene keeps ids per person so the preview can make boxes clickable.

New Gramps sources go into `SOURCES` of `port/tools/po_lib.py` as each batch ports them (`gramps/gen/plug/report/`, `gramps/gen/plug/menu/`, `gramps/plugins/textreport/`, `gramps/plugins/drawreport/`, `gramps/plugins/graph/`, `gramps/plugins/lib/libnarrate.py`…), then `just po-extract`. Saga's own strings (themes, tiling) go into Saga's catalogue.

## Dependencies

To be asked for at batch 2, each licence checked with `cargo deny check licenses` before it is added:

- A PDF writer: `krilla` (MIT OR Apache-2.0; fonts embedded as subsets, vector paths, gradients, images, PDF/A), with its dependencies (`pdf-writer`, `subsetter`, `skrifa`… all MIT or Apache-2.0 to be confirmed).
- Text shaping: `rustybuzz` (MIT), which `krilla` already uses for its own shaping, so measurement and output share one shaper. `skrifa` and `harfrust` are already in the lock file through GPUI; using `harfrust` instead is possible if `krilla` takes our glyphs as they are.

No other dependency is foreseen. The SVG writer, the layouts and the tiling are Saga's code.

## Questions for the user

Each with a proposed answer.

1. **Two crates**, `saga-reports` (content, depends on the engine) and `saga-chart` (drawing, knows no genealogy)? Proposed: yes.
2. **PDF and shaping**: `krilla` with `rustybuzz`, as above? The alternative is `svg2pdf` on `usvg` (one renderer, SVG converted to PDF), which ties the chart crate to `usvg`'s text layout and to GPUI's version of it. Proposed: `krilla`.
3. **The fonts**: copy Inter and Poppins (OFL 1.1) into `crates/saga-chart/fonts/`, and switch `saga-app` to that copy in the interface batch, so they exist once? Proposed: yes.
4. **Output formats in M8**: charts in PDF and SVG; text reports in PDF, HTML and plain text; ODF, RTF and LaTeX stay `later`. Proposed: yes.
5. **Gramps' options that only meant something to Graphviz or to `libtreebase`** (`dpi`, `ratio`, `spline`, `node_ports`, `nodesep`, `ranksep`, `shadowscale`…): accepted on the command line, so Gramps' command lines still work, and ignored, with the list recorded; the others mapped onto Saga's settings (`rank_dir` to orientation, `h_pages` and `v_pages` to the tiling grid, `scale_tree` and `resize_page` to fit or poster, `compress_tree` to the tidy layout). Proposed: yes.
6. **Themes**: Classique Saga by default; Moderne with the ancestor tree (batch 3); Éventail with the fan chart; Médaillons, Arbre vivant and Registre at batch 9. Do you want another style, or one of these first?
7. **Pedigree collapse in tree charts**: keep Gramps' repeated boxes and add a reference to the first ("see 12")? Proposed: yes, as a Saga addition, with an option to turn it off.
8. **Tiling defaults**: A4, automatic orientation, 10 mm margin, 15 mm overlap, crop marks, glue strips, labels, thumbnail and an assembly plan page. Proposed: yes; every value a setting.
9. **Text reports' look**: Saga's default style sheet, Gramps' style names kept so Gramps style sheets still load. Proposed: yes.
10. **`odstab.py`** (spreadsheet output) needs a zip and ODS writer: `later`, with `tabbeddoc.py` and `csvtab.py` in M8? Proposed: yes.
11. **Ledger statuses of the replaced units**: `libtreebase.py`, `fontscale.py`, `treedoc.py`, `svgdrawdoc.py`, `cairodoc.py`, `gtkprint.py`, `libcairodoc.py`, `cairobackend.py` to `n/a` with their reason; `graphdoc.py` `verified` for `GVDoc` only, its Graphviz part a recorded deviation; the drawn reports and graphs `verified` for their content, with the deviation "layout and drawing are Saga's". Proposed: yes.
