# The look of the text reports

The text reports had Gramps' layout: titles that differ from one report to the next, no running header, a family sheet drawn as a spreadsheet. The user chose a common look on a mock-up (2026-12-23). The content stays Gramps', but for the changes of words listed here and recorded in `port/notes.md` (M8); only the PDF changes.

## Steps

1. **The common look** (`crates/saga-reports/src/docgen/pdfdoc.rs`; `crates/saga-chart/src/typeset.rs`): the report's name small over the person's name, one style for the titles of the parts, grey names of fields, the report and the person recalled at the head of the pages after the first, "Produced with Saga" and the page number at the foot.
2. **The family sheet** (`family_group`): the couple's names as the title; the two spouses side by side in frames, headed "Husband" and "Wife" ("Partner" when the couple is not married or the gender is not known), their parents as "Son of…" and "Daughter of…"; the children as a list without a grid, a child never cut between two pages (`FamilyGroup.compose_family`).
