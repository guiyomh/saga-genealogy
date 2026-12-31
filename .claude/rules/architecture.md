---
paths:
  - "crates/**"
  - "Cargo.toml"
---

# Architecture

`docs/architecture.md` describes the layers and says where new code goes. Read it before adding a crate, a dependency between crates, or a module.

- Dependencies point down: show (`saga-app`, `saga-cli`), act (`saga-usecases`), know how (`saga-calc`, `saga-reports`, `saga-gedcom`, `saga-xml`, `saga-net`…), keep (`saga-db`), name (`saga-model`, `saga-date`, `saga-i18n`). Ask the user before adding a dependency between two crates. `just layers-check` enforces the direction: it knows the layer of each crate and the dependencies allowed inside a layer.
- A rule exists once. Before writing one in `saga-app` or `saga-cli`, look for it in the other; if both need it, it goes below them.
- No transaction in `saga-app` or `saga-cli`: what opens, changes, imports or exports a tree goes in `saga-usecases`. `just layers-check` enforces it.
- A transaction goes through `DbGeneric::with_txn`, which takes everything back when the work fails; after a bare `transaction_begin`, every error must reach `transaction_abort`.
- Network code goes in `saga-net` only, the one crate that depends on `ureq`; reading the answers stays in `saga-calc`.
- A new trait between crates needs two implementations, one of which may be a test's.
- What leaves a tree through a proxy (private, living, filter) is read by handle (`get_person_from_handle`…): the iterators (`iter_people`…) may give objects that are not sanitized. An export reads `saga_usecases::visible::VisibleDb`, whose iterators are clean.
- Moving code and changing what it does are separate commits; a moved module keeps its header and tests, and the ledger lines and notes that name it follow in the same commit.
- In `saga-app`, a source goes in the folder of its subject (`person/`, `media/`…), never at the root of `src`. `model.rs` holds the logic: it does not use GPUI, and arrives with its tests. `view.rs` keeps the state and answers the clicks; when it is long, the parts that need its state are in files of `view/`, and a long model in files of `model/`. `components/` receives data and draws; only a large screen needs one, and small functions of one subject stay in one file.
- In `saga-app`, a component that two subjects draw goes in `ui/`, unless it draws the data of one of them: it then stays in the `components/` of that subject (`person/sheet/components/people.rs`), where the other takes it. A screen takes nothing from the view of another. `ui/` knows no screen, and a screen does not use the main window (`shell/`): it sends an event, and reads the open tree through the `OpenTree` the window gives it (`open_tree.rs`).
- In `saga-app`, two modules never use each other, even through others: what both need goes in a module of its own. `just app-check` enforces the arrangement, without exceptions.
