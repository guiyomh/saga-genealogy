# The themes of the fan chart

Status: approved by the user (2026-12-23): the four styles, Lignées by default, and civil status lights as an option, on every graphical report that shows people and on no text report.

The user remarked (2026-12-23) that the three themes of the fan chart look the same. They do: `Theme::eventail`, `Theme::classique_saga` and `Theme::moderne` share one palette, and a fan has no boxes or branches, so only the width of the lines and the text size differ. With a white background nothing tells them apart. The fan also comes out smaller than the sheet.

The content stays Gramps': the same people, lines of text, title and options. Only the drawing changes, which is Saga's (`port/notes.md`, M8, "Charts are Saga's own").

## Styles

Mock-ups on a fictional tree, seven generations; each becomes a theme of the fan chart, in place of the three of today.

| Style | Look |
|---|---|
| Lignées | A colour for each grandparent's line, lighter outwards; tells the four branches apart at a glance |
| Parchemin | Tans and sepia ink, a double rule around the fan, dashed places for the ancestors not found; to frame |
| Dégradé | A colour for each generation, from fir green to coral |
| Épuré | No fills: names in the colour of the gender under thin arcs; saves ink |

## Batches

1. **Themes** (`crates/saga-chart/src/style.rs`, `fan.rs`; `crates/saga-reports/src/drawreport/{chartstyle,fanchart}.rs`). A theme of a fan gives each wedge its fill, line and ink from its generation, its line of ancestors and its gender; names stand out from dates. The options "background" and "black and white" keep working in every style. The old theme values saved in `report_options.xml` or given on the command line fall back to a style without an error.
   The civil status lights (`crates/saga-chart/src/light.rs`, `crates/saga-calc/src/sourcing.rs`): an option of the fan, the trees, the graphs and the timeline, off by default, with a legend; the rule is the person list's.
2. **Filling the sheet** (`crates/saga-reports/src/drawreport/output.rs`, `fan_scene`, `fan_probe`). The scale is computed from a first drawing at 10 mm to a ring, where the title and the smallest text do not shrink with the fan and take too large a share; the scale is found from the size at which it is printed instead. Whether a chart on one sheet keeps Gramps' 2.54 cm margins or takes smaller ones is asked of the user with the result in hand.
3. **The screen** (`crates/saga-app/src/reports*.rs`), done with batch 1: the words "Chart style", "Theme" and "Black and white" in the interface's language, and the fonts of the preview, which names Inter and Poppins in its SVG and seems to get a fallback.

Each batch: a test that fails without it, the oracle tests of the fan chart unchanged, pages shown to the user, `just check`, a line in `port/notes.md`, a commit on the user's OK.
