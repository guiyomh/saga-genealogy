# Normalise sources from web links

A Saga addition: Gramps 6.0.8 ships no tool for this (nothing in `gramps/plugins/tool/`). It turns sources whose text holds links to archive websites into Gramps' recommended shape: the website is a Repository, each register is a Source, and the precise record is a Citation that opens its page in one click. Record it in `port/notes.md` as an addition, under the milestone the coordinating session chooses.

## Why

Trees imported from GEDCOM (Geneanet exports among them) often hold one Source per record, with the permalink in the Source's title, no Repository, an empty Citation page and one Citation per Source. Nothing then groups the records of one register or one archive, and the link cannot be opened.

## Target shape

- **Repository**: one per institution or website, type `Archive` (`Website` for Geneanet), its home page as a `Url` of type `WEB_HOME`. An ARK authority is recognised by its NAAN, whatever the host: one archive may serve the same NAAN from several hosts.
- **Source**: one per register, with a `RepoRef` to its Repository. Its title is provisional and offline, for the user to rename: the repository and what its records are about, the places and years of the events its citations source ("Archives départementales de l'Aisne — Laon, 1897–1914"), or else its key ("…, registre ark:/42067/xxxx"). A `SrcAttribute` of custom type `ARK` (or `Register` for non-ARK sites) holds the register's key, so that a second run finds the Source again instead of making a new one.
- **Citation**: one per record link. `page` gets a readable label ("vue 453", from the URL's view number or image name). The permalink goes in a note of type `Citation` whose text is the URL with a `LINK` styled-text tag over it, as Gramps' GEDCOM importer stores an FTM `_LINK` (`GedcomParser.__citation_link`, gramps/plugins/lib/libgedcom.py): it survives a GEDCOM export (`NOTE`) and is a link in Gramps and Saga. A citation attribute was ruled out because the GEDCOM exporter drops it.

## Recognised links (first version)

A built-in table in `saga-calc`, each entry giving the institution, its Repository name and home page, the hosts, and how to read the register key and the view from a URL:

- ARK permalinks of French departmental archives: `…/ark:/<NAAN>/<register>[/daogrp/0/<view>|/dao/0/<view>|/<n>/<base64 image name>]`. The register is `ark:/<NAAN>/<register>`. The table starts with the NAANs met so far and is easy to extend; an unknown NAAN is reported, not guessed.
- Archinoe viewer links without ARK (Loire-Atlantique's former site): the register key is the `id` parameter.
- Arkothèque pages (Loire-Atlantique's present site): the register is the `detail` parameter, the view the last number of the fragment, counted from 0.
- The archives of the other departments: the hosts of `websearch/registers.csv`, but those several departments share.
- Links that name a record and no register (the Côtes-d'Armor, Agatha's `/data/acts/`): one Source per site, the record's identifier as the page.
- Geneanet registers: `geneanet.org/registres/view/<register>/<view>`.
- Agatha (Belgian State Archives): the register is the image path's directory.
- Geneanet trees of other users: `gw.geneanet.org/<user>?n=…&p=…`. Repository "Geneanet" (type `Website`), one Source per user tree (`<user>`), the person page as the citation's link.

Anything else is listed as not recognised and left alone.

## Rewriting

- Each URL of a Source's text becomes one Citation. A Source with several URLs gets one Citation per URL, each referenced wherever the original Citation was.
- The original Citation keeps its handle, date, confidence, notes and media; it moves to the register Source and gets its page and link note. Extra Citations for the other URLs of the same Source copy those fields.
- What remains of the original title once the URLs are taken out (for example "First Last user (…)") is kept in the citation's link note, before the link.
- A Source left without citations, attributes, notes or media is removed. One that still holds something is kept and reported.
- Existing Repositories and Sources with the same key are reused (idempotent).

## Run

- **Dry run first, always.** The tool computes the whole plan without writing anything, and shows it before any change; nothing is written until the user applies it. The plan is a value (`NormalizePlan`) that applying executes as is, so what the preview shows is exactly what will be written.
- **What the preview shows**, object by object:
  - A summary at the top: Repositories to create and to reuse, Sources to create and to reuse, Citations to change and to create, Sources to remove, Sources kept though emptied of their links (and why), links not recognised.
  - A tree Repository → Source → Citation. Each object is marked **new**, **reused** (with its Gramps ID) or **changed**, and shows the fields it will get: the Repository's name, type and home page; the Source's provisional title, its `ARK`/`Register` attribute and its `RepoRef`; for each Citation, its Gramps ID, the page label, the link note's text, its source before and after, and the people, families and events that cite it.
  - The Sources to remove, with their Gramps ID and title.
  - The links not recognised, with the Source they sit in, so they can be fixed by hand.
- **Choosing what to apply.** Each Repository and each register (Source) has a tick box, ticked by default. Unticking a Repository unticks all its registers; unticking a register leaves out its Citations, which stay on their original Source with their URL untouched, and that original Source is then not removed. The summary counts are recomputed on what stays ticked. The selection is a filter on the plan (`NormalizePlan::without`), so the plan applied is still exactly the plan shown.
- **Applying.** From the preview, Apply writes the ticked part of the plan; Cancel leaves the tree untouched. A link left out is left as it was, and a later run proposes it again. The preview can be copied as text, and the command line prints the same text.
- **One undoable transaction** (`DbTxn`, not a batch transaction), so Edit > Undo takes it back.

## Where

- `crates/saga-calc/src/tool/normalizesources.rs`: the URL table and parsing, the plan (pure, tested on its own), and applying it in one transaction. Unit tests with synthetic URLs and a synthetic tree; no real data in fixtures.
- `crates/saga-app`: an entry in the Tools section (`tools.rs`, Processing category) and a screen with the preview and Apply. The person sheet shows "Open the record ↗" for each link of a citation's notes (`cx.open_url`), since the link leaves the source's title.
- `crates/saga-cli`: `-a tool -p name=normalizesources` prints the preview only (dry run by default); `-p name=normalizesources,apply=1` applies it and prints the same report. `exclude=<key>[;<key>…]` leaves out Repositories or registers by their key (NAAN, `ark:/…`, host), as unticking does.

## Open points

- Whether the table becomes user-editable (a JSON file in Saga's user directory) in a later version.
- Fetching the registers' real titles online (IIIF manifests) was set aside for now: it needs network access and a new HTTP dependency.
