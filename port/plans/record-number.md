# The number of a record

A Saga addition, at the user's request (2026-12-23): Gramps 6.0.8 has no field for the number of a record. A register's view often holds several records, and "Normalise sources from web links" (`port/plans/normalize-sources.md`) makes one citation per link, so several citations read "view 122" and nothing says whether they are one record or several.

## Where the number is kept

In the page of the citation (Volume/Page), after the place: `view 122, record no. 3`, in the language of the interface. Nothing is added to the format, so Gramps shows it and keeps it. `saga_calc::recordnumber` splits a page into its place and its number and joins them again; it reads the usual wordings in English and French. A page whose parts were not changed stays as it was written (`saga_usecases::labels::record_page`).

## Where it is shown

- **The citation's editor**: "Record number" beside "Volume/Page", and the text saved under them (`saga_app::records::record_editor`).
- **The hierarchy of sources**: "Record no. 3 · view 122", then what the record is about, "Birth of ...", which the text filter also searches. A citation without a number has the shortcut "+ record no." when another citation of its source has the same place; not on every citation, since many sources have no numbers. Rows stay in the order of the pages.
- **The panel of a citation**: the image, what the record is about, its number (a click changes it, `saga_usecases::edit::save_record_number`), its place, date and confidence, the archive's page, who it concerns, its source and repository; its media, notes, "Used by" and other links are folded under "Details".

What a record is about comes from what cites it: `saga_calc::tool::duplicaterecords::subjects` gives the events with their people, and the people and families; `saga_usecases::labels::record_title` names them.

## Find duplicate records

A tool of its own (`saga_calc::tool::duplicaterecords`, `ToolId::DuplicateRecords`), for citations only. It groups the citations of one source:

- **Same record**: same place, number, year and kind of event. Ticked at first.
- **To check**: same number, but something differs or is not known.
- **Number missing**: same place, one at least without a number. The user gives the numbers, or ticks those that are one record.

Citations with different numbers are never proposed together, nor citations with an empty page. Nothing is written before Merge, which merges the ticked citations of each group into the first one, all in one transaction. The one kept takes the number and the date it lacks; notes with the same text, type and privacy are kept once, and a note removed that way is deleted when nothing else uses it. The merge of two citations is Gramps' own (`MergeCitationQuery`, run in the caller's transaction by `execute_in`).

Gramps' "Merge Citations" stays as it is: it merges by source and page without a preview, so on Gramps' example tree, where most pages are empty, it merges nearly all the citations.
