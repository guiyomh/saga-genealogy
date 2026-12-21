//! Port of the database cases of gramps/gen/lib/test/schema_test.py, which waited for the XML import: every object of `example.gramps` is valid against the JSON Schema of its class. The cases on objects without a database are ported in saga-model's tests.
//!
//! Gramps generates one case per object (`test_schema_CLASS_HANDLE`) in the test class of its class; here one test per class runs them all, with saga-model's schema checker (Gramps uses the `jsonschema` package).

mod common;

#[path = "../../saga-model/tests/common/mod.rs"]
mod model_common;

use saga_db::generic::{DbGeneric, DbObject};
use saga_model::baseobj::BaseObject;
use saga_model::json_utils::object_to_dict;

/// `BaseTest._schema_test` on every object of a class.
fn schema_test<T: DbObject + BaseObject>(db: &DbGeneric) {
    let schema = T::get_schema();
    let mut count = 0;
    for obj in db.iter_objects::<T>() {
        let obj = obj.unwrap();
        let instance = object_to_dict(&obj);
        if let Err(errors) = model_common::schema::validate(&schema, &instance) {
            panic!("JSON Schema validation error: {errors:?} in {instance}");
        }
        count += 1;
    }
    assert!(count > 0);
}

macro_rules! class_test {
    ($module:ident, $test:ident, $class:ty) => {
        mod $module {
            #[test]
            fn $test() {
                super::schema_test::<$class>(&crate::common::example_db());
            }
        }
    };
}

class_test!(person_test, test_schema_person, saga_model::person::Person);
class_test!(family_test, test_schema_family, saga_model::family::Family);
class_test!(event_test, test_schema_event, saga_model::event::Event);
class_test!(place_test, test_schema_place, saga_model::place::Place);
class_test!(
    repository_test,
    test_schema_repository,
    saga_model::repo::Repository
);
class_test!(source_test, test_schema_source, saga_model::src::Source);
class_test!(
    citation_test,
    test_schema_citation,
    saga_model::citation::Citation
);
class_test!(media_test, test_schema_media, saga_model::media::Media);
class_test!(note_test, test_schema_note, saga_model::note::Note);
class_test!(tag_test, test_schema_tag, saga_model::tag::Tag);
