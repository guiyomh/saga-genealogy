//! Port of the `DatabaseCheck` part of gramps/gen/lib/test/serialize_test.py, which waited for the XML import; the rest of the file is ported in saga-model's tests.
//!
//! Gramps generates two cases per object of `example.gramps`; here one test per class runs them on every object. `test_data` checks Gramps' `DataDict` (attribute access, the `_object` cache built on the first method call): Saga's raw data is plain JSON, so only what it can hold is checked — a dictionary with the handle of the object, whose `data_to_object` gives an object of the right class and handle.

mod common;

mod database_check {
    use saga_db::dbconst::ObjKey;
    use saga_db::generic::{DbGeneric, DbObject};
    use saga_model::baseobj::BaseObject;
    use saga_model::citation::Citation;
    use saga_model::event::Event;
    use saga_model::family::Family;
    use saga_model::json_utils::{data_to_object, object_to_dict};
    use saga_model::media::Media;
    use saga_model::note::Note;
    use saga_model::person::Person;
    use saga_model::place::Place;
    use saga_model::repo::Repository;
    use saga_model::src::Source;
    use serde_json::Value;

    fn run<T: DbObject + BaseObject>(db: &DbGeneric) {
        let key: ObjKey = T::KEY;
        let handles = db.get_handles(key);
        assert!(!handles.is_empty());
        for handle in handles {
            let obj: T = db.get_from_handle(&handle).unwrap();
            // test_serialize
            let json_data = object_to_dict(&obj);
            let obj2 = data_to_object(&json_data).unwrap();
            assert_eq!(obj.serialize(), obj2.serialize(), "{handle}");
            // test_data
            let data = db.get_raw_data(key, &handle).unwrap();
            assert!(data.is_object(), "Ensure that the data is a dict");
            assert_eq!(
                data["handle"],
                Value::from(handle.clone()),
                "Test attribute access"
            );
            if obj.class_name() == "Person"
                && let Some(first) = data["parent_family_list"]
                    .as_array()
                    .and_then(|l| l.first())
            {
                assert!(first.is_string(), "Test list access");
            }
            assert!(data.get("_object").is_none(), "Object not created");
            let object = data_to_object(&data).unwrap();
            assert_eq!(
                object.get_object_state()["handle"],
                data["handle"],
                "Object is correct"
            );
            assert_eq!(
                object.class_name(),
                obj.class_name(),
                "Object is correct type"
            );
        }
    }

    #[test]
    fn test_person() {
        run::<Person>(&crate::common::example_db());
    }

    #[test]
    fn test_family() {
        run::<Family>(&crate::common::example_db());
    }

    #[test]
    fn test_event() {
        run::<Event>(&crate::common::example_db());
    }

    #[test]
    fn test_place() {
        run::<Place>(&crate::common::example_db());
    }

    #[test]
    fn test_repository() {
        run::<Repository>(&crate::common::example_db());
    }

    #[test]
    fn test_source() {
        run::<Source>(&crate::common::example_db());
    }

    #[test]
    fn test_citation() {
        run::<Citation>(&crate::common::example_db());
    }

    #[test]
    fn test_media() {
        run::<Media>(&crate::common::example_db());
    }

    #[test]
    fn test_note() {
        run::<Note>(&crate::common::example_db());
    }
}
