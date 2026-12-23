---
paths:
  - "crates/**"
  - "Cargo.toml"
---

# Architecture

`docs/architecture.md` describes the layers and says where new code goes. Read it before adding a crate, a dependency between crates, or a module.

- Dependencies point down: show (`saga-app`, `saga-cli`), act (`saga-usecases`), know how (`saga-calc`, `saga-reports`, `saga-gedcom`, `saga-xml`…), keep (`saga-db`), name (`saga-model`, `saga-date`, `saga-i18n`). Ask the user before adding a dependency between two crates.
- A rule exists once. Before writing one in `saga-app` or `saga-cli`, look for it in the other; if both need it, it goes below them.
- No new transaction in a view (`*_view.rs`, `*_editor.rs`, `shell.rs`): changing a tree goes in `saga-usecases` or, until it exists, in a module of `saga-app` without GPUI.
- No new network code in `saga-calc`, and none in a report, an importer or an exporter.
- A new trait between crates needs two implementations, one of which may be a test's.
- What leaves a tree through a proxy (private, living, filter) is read by handle (`get_person_from_handle`…): the iterators (`iter_people`…) may give objects that are not sanitized.
- Moving code and changing what it does are separate commits; a moved module keeps its header and tests, and its ledger lines and notes follow in the same commit.
