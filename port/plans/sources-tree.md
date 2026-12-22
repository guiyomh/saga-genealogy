# Sources as a tree

The Sources screen shows repositories, sources and citations in three separate tabs, and the user gets lost in them. The user chose (option B+C of the design discussion) a first tab "Hierarchy" that shows them as one tree, repository → source → citation, as the Places screen shows its hierarchy; the three flat lists stay behind it.

## What Gramps does

Gramps 6.0.8 has a Citation Tree View (`gramps/plugins/view/citationtreeview.py`, `CitationTreeView`; model `gramps/gui/views/treemodels/citationtreemodel.py`, `CitationTreeModel`, with the cells of `citationbasemodel.py`):

- Two levels (`get_tree_levels`: Source, Citation): every source at the top (`add_row`), each citation under its source (`add_row2`), added first when a filter left it out.
- Shared columns (`COLUMNS`): "Source: Title or Citation: Volume/Page", ID, Date, Confidence, Private, Tags, Last Changed, then the source's Author, Abbreviation and Publication Information. A cell that does not apply to a level is empty. Visible by default: title/page, ID, author, publication.
- The filter and the search apply to the citations (the navigation type is Citation): a kept citation shows under its source; a source without a kept citation is hidden.
- "Add citation" (`share`) adds a citation to the selected source, or to the source of the selected citation; "Add source" adds a source; Edit opens the editor of the selected row's kind (`get_source_or_citation`).

## What Saga shows

- **Tab "Hierarchy"**, first and default, then Sources, Citations, Repositories as today.
- **Levels**: repositories at the top, each source under the repository of its first `RepoRef`, as a place sits under the place of its first reference; sources without a repository under a last group "No repository". Under each source its citations, as `CitationTreeModel`. A source held by several repositories appears once; its detail panel lists all of them.
- **Columns**: Gramps' tree columns, the first one titled "Name / Title / Volume/Page" since it also holds the repository's name, plus a "Citations" count (a source's citations, a repository's total).
- **Header count**: "9 repositories · 396 sources · 660 citations".
- **Detail panel** by the row's kind: repository (type, address, its links, sources), source (as today), citation (as today, plus the record's web link from its note of type Citation, as the normalisation tool stores it, clickable), and the group (how many sources, and a pointer to "Normalise sources from web links").
- **Search**: a row found shows with its ancestors open; a source found can still be opened to see its citations (also for places). The rules are Gramps' citation sidebar filter, as in Gramps' tree.
- **New**: contextual buttons: nothing or a repository selected → "+ Source" (in that repository), a source or a citation selected → "+ Citation" (in that source, Gramps' `share`); "+ Source" and "+ Repository" stay at hand.
- **Double click** opens the editor of the row's kind; on the group, it opens or closes it.

## Steps

1. `list_view`: a row may carry its own kind (`Row::kind`) and be a group heading (`Row::group`); selection, double click, Edit and Delete use the row's kind; a model may give several "+ New" actions, depending on the selected row, and a summary of its rows; a filtered tree lets a found row be opened; a group sorts last.
2. `source_list`: the Hierarchy tab, porting `CitationTreeModel.add_row`/`add_row2` and the tree view's columns, with the repository level and the group as Saga additions.
3. `shell`: "+ Citation" in a source, "+ Source" in a repository.
4. Tests (`crates/saga-app/tests/`), `port/notes.md` (M7), the ledger line of `gramps/plugins/view/`, then a check in the app on a copy of the user's tree.
