# Normalise places

A Saga addition: Gramps 6.0.8 ships no tool for this. Nothing in `gramps/plugins/tool/` touches places; "Extract Place Data" (`extractcity.py`) went when Gramps 5.0 made places hierarchical, and the addons that do part of it (PlaceCleanup, which asks GeoNames online, and PlaceCompletion) are not in `upstream/`. Record it in `port/notes.md` as an addition, under the milestone the coordinating session chooses.

The tool reuses what Saga has already ported: `MergePlaceQuery` (`crates/saga-calc/src/merge/mergeplacequery.rs`) to merge, the way `PlaceImport.generate_hierarchy` (`crates/saga-db/src/libplaceimport.rs`) creates missing parents and links a place to them, `PlaceType`, the dated alternative names of `PlaceName` and the dated `PlaceRef`.

## Why

Trees imported from a Geneanet GEDCOM have flat places: the whole text is the place's name and title ("Benay, 02066, Aisne, Picardie, France"), the type is Unknown, there is no enclosing place, no coordinates and no code. One commune shows under many spellings (case, hyphens, accents, "St" for "Saint", spaces around commas); the second field is an INSEE code, a postal code, a département number or empty; a lieu-dit is written "Lieu-dit - Commune, …"; old and new regions mix (Picardie, Hauts-de-France). Two communes may share a postal code (Béthisy-Saint-Martin and Béthisy-Saint-Pierre, 60320), so neither the postal code nor the text alone can tell two places apart.

## Target shape

- A hierarchy, each level a place of its own with its type: Country → Region → Department (France) or Province (Belgium) → commune → Locality (lieu-dit). The commune's type is an open point (City "Ville", Municipality, or a custom "Commune").
- Each level has its official name (Wikidata's label in the place's language) as its name, and the names it had or has in other languages or at other times as dated alternative names (Saint-Même-le-Tenu until 2015, Machecoul-Saint-Même after; Bruges, Brugge).
- The commune's `code` is its official code: INSEE in France, NIS in Belgium. A postal code met in the title is not kept as the code (it is dropped: see Decisions).
- Coordinates (`lat`, `long`) on the communes, from Wikidata, in Gramps' decimal text form.
- The enclosing place references carry dates where Wikidata has them (Bruges in the Lys département from 1795 to 1814), since a Gramps `PlaceRef` has a date.
- The place's title is the names up the current hierarchy, as `PlaceImport` writes it, so that a tree shown with `place-auto` off still reads well.

## Source of reference: Wikidata, with a local cache

- **Why Wikidata**: it covers every country, knows communes that merged or disappeared and the dated hierarchy (`P131` with `P580`/`P582` qualifiers), holds the INSEE (`P374`) and NIS (`P1567`) codes, the coordinates (`P625`) and names in every language, and its data is CC0.
- **What is sent**: place names, codes and département names only, never people, as SPARQL queries to `query-next.wikidata.org` with a User-Agent naming Saga. Queries are batched (`VALUES`) and spaced, one at a time.
- **Cache**: each answer is kept as JSON in Saga's user directory (`places-cache/`, one file per Wikidata item and one per lookup key), so a second run, the preview and the command line work offline. The cache can be emptied from the screen.
- **Offline**: without network or with the lookup turned off, the tool still splits, types and merges from the text alone, and lists what it could not confirm.
- **Dependency**: `ureq` 3 with `native-tls` is already in the workspace (`saga-app`, remote media). The tool would add it to `saga-calc` (or a small crate), behind a trait so that the core and the tests never touch the network. To confirm with the user before adding.

## Steps of the tool

1. **Split** each flat place title: fields on commas (and the `..` and `;` met in real trees), lieux-dits on " - ", parentheses, codes (five digits or 2A/2B), known département, region and country names after normalisation (case, accents, hyphens, "St"/"Ste", old names such as "Loire Inférieure"). Pure, tested on synthetic titles.
2. **Group** the places that are the same once normalised: same commune key and same département when either knows it, and same lieu-dit. These groups are certain.
3. **Look up** each commune on Wikidata (from the cache first): by its INSEE or NIS code when the title has one that matches, else by name within the département or province. A code that is a postal code is recognised as not matching and set aside. The answer gives the official name, code, coordinates, types, dated parents up to the country, and other names.
4. **Group again** what the lookup shows to be the same commune (Berne and Berné, both 56014).
5. **Plan**: which places to keep (the oldest Gramps ID of each group), which to merge into it, which enclosing places to create or reuse (an existing place with the same Wikidata item or code is reused), and what each place gets. `build_plan` writes nothing; the plan is a value applied as is.
6. **Apply** the ticked part of the plan in one transaction, "Normalise places", that Edit > Undo takes back.

## Preview and choice

- A summary: places to merge, places created (countries, regions, departments, communes), places changed, places not found on Wikidata, places left alone.
- A tree Country → … → commune → lieu-dit, each node marked **new**, **reused** (Gramps ID) or **changed**, showing its name, type, code, coordinates, dated parents and alternative names, and under it the original places it replaces with their Gramps ID, old title and the number of events that use them.
- A tick box per commune and per merge. Certain merges (step 2, or same code from Wikidata) are ticked; doubtful ones (similar spelling only, "la brounière" and "la Bronnière") are proposed unticked. Places not found are listed for hand work.
- Copy the preview as text; the command line prints the same text.

## Where

- `crates/saga-calc/src/tool/normalizeplaces.rs`: splitting, grouping, the plan and applying it; the `PlaceLookup` trait. Unit tests with synthetic titles and a fake lookup; no real data and no network in tests.
- The Wikidata lookup and its cache: in `saga-calc` behind the trait (or a small crate if the dependency should stay out of `saga-calc`), tested on small synthetic JSON answers shaped like Wikidata's (`.claude/rules/data.md`: fixtures come from Gramps or are synthetic).
- `crates/saga-app`: an entry in the Tools section (Family Tree Processing) and a screen with the preview, the tick boxes, Copy and Apply; the lookup runs on a background thread with a progress line.
- `crates/saga-cli`: `-a tool -p name=normalizeplaces` prints the preview (dry run); `apply=1` applies it; `offline=1` uses the cache only.

## Decisions

- The commune's place type is a custom "Commune" (user's choice); a lieu-dit is a Locality.
- The Region level is kept, dated from Wikidata (Picardie until 2015, then Hauts-de-France). When every enclosing place is dated, the earliest is opened towards the past.
- The postal code found in a title is dropped: the commune's code is its INSEE (or NIS) code.
- The title is set to the names up the current hierarchy, as `PlaceImport` writes it.
- Lieux-dits stay under their commune as Locality, without code or coordinates; near-duplicate spellings are merged as doubtful, unticked.
- Places with no commune found are left alone and listed; a commune not found whose context names a known département is put under it, doubtful.
- The cache is shared by every tree and an answer expires after six months (offline, an older one still serves).
- The User-Agent carries the researcher's email of the preferences when there is one, nothing otherwise.

## Where it stands

- Done: `saga_calc::tool::normalizeplaces` (split, resolve, plan, apply in one undoable transaction) `saga_calc::tool::wikidata` (the `PlaceLookup` trait, the items) and `saga_net::wikidata` (API and query service, cache, throttling, retries, gzip, User-Agent), in `saga-calc` until step 4 of `port/plans/usecases.md`; the command line (`-a tool -p name=normalizeplaces`, dry run unless `apply=1`); the Tools screen (lookup on its own thread with its progress, preview with tick boxes, places left alone, Copy the preview, Apply, offline, Forget Wikidata's answers); the French strings.
- Tests: `crates/saga-calc/tests/normalizeplaces_test.rs` and the unit tests of these modules (a synthetic Wikidata, no network); `crates/saga-app/tests/tools_test.rs` `normalize_places_previews_then_applies`; `crates/saga-cli/tests/cli_test.rs` `normalizeplaces_offline_writes_nothing`.
- Tried by hand, dry run only, on a copy of a real tree kept out of the repository.
- Then: "Suggest with Wikidata" in the place editor (`normalizeplaces::suggest`), which fills a place from one suggestion; and the editor keeps a custom place type such as "Commune".
- Not done: no ledger line (a Saga addition, not a Gramps unit); the milestone of the note in `port/notes.md` is the coordinating session's choice. Places already in a hierarchy are not read; a second pass over them (to add codes or coordinates) would be a later step.
