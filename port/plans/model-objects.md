# Porting a model object

How to port one class of `gramps/gen/lib` to `crates/saga-model/src/<module>.rs`. Read `CLAUDE.md`, `.claude/rules/` and the M2 notes in `port/notes.md` first, then the foundation: `baseobj.rs`, `tableobj.rs`, `secondaryobj.rs`, `primaryobj.rs`, the mixins (`privacybase.rs`, `refbase.rs`, `tagbase.rs`, `citationbase.rs`, `notebase.rs`, `placebase.rs`, `datebase.rs`, `mediabase.rs`) and `json_utils.rs`. Use the Gramps types already ported (`AttributeType`, `EventType`…, trait `GrampsType`) and `saga_date::Date`.

## Shape

- One Rust module per Gramps module, starting with `//! Port of gramps/gen/lib/<module>.py`; the struct has the Gramps class name and its public attributes as public fields, with the Gramps names, in the order `__init__` sets them.
- Each Gramps base class becomes a trait implementation: `BaseObject` and `FromState` (`baseobj.rs`) for every object; `SecondaryObject` with its `is_equivalent`, or `TableObject` and `BasicPrimaryObject` for primary objects; the mixin traits for `PrivacyBase`, `CitationBase`, `NoteBase`… A mixin that holds objects (`AttributeBase`, `AddressBase`, `UrlBase`, `MediaBase`, `LdsOrdBase`, `SurnameBase`, `LocationBase`, `EventBase`…) becomes a trait in its own module, with accessor methods for the list and default methods for the behaviour, like `citationbase.rs`.
- `serialize` returns the Gramps tuple as a JSON array, item for item; `get_object_state` returns the dictionary Gramps writes, keys in Gramps order with `_class` where Gramps puts it (the oracle checks both); `set_object_state` reads what is present and keeps the rest; `get_schema` builds the Gramps schema with titles translated through `saga_i18n::glocale()` (the entries of `gramps/gen/lib/` are in the copied catalogues).
- Python methods keep their names in Rust case. Methods that return children for the mixins (`get_citation_child_list`, `get_note_child_list`, `get_handle_referents`, `get_text_data_child_list`…) return trait objects, with a `_mut` version where Gramps changes the children.
- `merge(&mut self, acquisition: &Self)` follows the Gramps `merge` and the `_merge_*` helpers exactly. For a secondary object, write it inside `impl SecondaryObject`, not as an inherent method: the list merges of the mixins (`reflist.rs`) call the trait method, whose default does nothing, as Gramps `BaseObject.merge`.
- Add the class to `REGISTRY` in `json_utils.rs` (one line, alphabetical order) and the module to `lib.rs` (one line, alphabetical order).

## Tests

- Port the Gramps tests of the class under their names: the classes of `gramps/gen/lib/test/merge_test.py` named after it (`AddressCheck`, `AddressBaseCheck`…), `styledtext_test.py` for styled text. A test that needs a class another group ports waits for it: say so in the ledger.
- Write an oracle script `port/tools/oracle/<group>_fixture.py`: load the real classes with `gramps_shim.load_lib_package()` (and `load_lib("json_utils")`), build many random objects through the Gramps setters (with children, dates, handles, privacy), and record for each: `serialize()`, `json_utils.object_to_dict()`, `get_text_data_list()`, `get_referenced_handles_recursively()`, `is_equivalent` and `merge` on pairs, `matches_string` on a few patterns, and the schema. Add it to the `oracle` recipe of the `justfile`. Compare everything in `crates/saga-model/tests/<group>_oracle.rs`, strictly: a missing or extra key is a difference (see `crates/saga-date/tests/date_oracle.rs`). Check round trips: `unserialize(serialize())`, `set_object_state(get_object_state())` and `json_utils::data_to_object`.
- For `schema_test.py`, validate with `crates/saga-model/tests/common/mod.rs` (`mod common;` in the test file), the shared checker of the Gramps schema keywords.
- Check that deliberate bugs make the oracle fail, then restore the code.

## Records

- Update the ledger line of each module: `verified` with the oracle and the ported Gramps tests as proof, or `partial`/`ported` with what is missing.
- Add a bullet per module or group to `port/notes.md`, M2: API choices, Gramps quirks kept on purpose, deviations.
- `just check` must pass.

## Shared files

Several groups are ported in parallel on separate branches. Keep changes to shared files (`lib.rs`, `json_utils.rs` `REGISTRY`, the `justfile`, the ledger, the notes) to their own lines. Do not change the foundation; if a group needs something in it, add it with a default that keeps the current behaviour, and say so in the report. Do not port the classes of another group: if you need one that is not there yet, port what does not depend on it and leave the rest `partial`.
