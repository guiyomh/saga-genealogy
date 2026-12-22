//! Saga's tests of `JSONSerializer` (gramps/gen/lib/serialize.py) and of the helpers of gramps/gen/lib/json_utils.py it calls, which Gramps does not test. The expected strings are what Gramps 6.0.8 returns for the same values (run through `port/tools/oracle/gramps_cli.py`'s environment).

use saga_model::json_utils::{data_to_string, remove_object};
use saga_model::person::Person;
use saga_model::researcher::Researcher;
use saga_model::serialize::{JsonSerializer, Metadata};
use serde_json::json;

#[test]
fn object_to_metadata_matches_gramps() {
    let mut owner = Researcher::default();
    owner.set_name("Ann".into());
    saga_model::locationbase::LocationBase::set_city(&mut owner, "Lyon".into());
    let cases = [
        (
            Metadata::Other("list".into(), json!(["a", "b"])),
            r#"{"type":"list","value":["a","b"]}"#,
        ),
        (
            Metadata::Tuple(vec![json!("x"), json!(1)]),
            r#"{"type":"tuple","value":["x",1]}"#,
        ),
        (
            Metadata::Researcher(owner),
            r#"{"type":"Researcher","value":{"street":"","locality":"","city":"Lyon","county":"","state":"","country":"","postal":"","phone":"","name":"Ann","addr":"","email":"","_class":"Researcher"}}"#,
        ),
        (
            Metadata::Other("str".into(), json!("V1")),
            r#"{"type":"str","value":"V1"}"#,
        ),
        (
            Metadata::Other("NoneType".into(), json!(null)),
            r#"{"type":"NoneType","value":null}"#,
        ),
        (
            Metadata::Other("dict".into(), json!({"k": [1, 2.5]})),
            r#"{"type":"dict","value":{"k":[1,2.5]}}"#,
        ),
    ];
    for (value, string) in cases {
        assert_eq!(JsonSerializer::object_to_metadata(&value), string);
        assert_eq!(JsonSerializer::metadata_to_object(string).unwrap(), value);
    }
    assert_eq!(
        JsonSerializer::metadata_to_object(r#"{"type":"set","value":["a"]}"#).unwrap(),
        Metadata::Set(vec![json!("a")])
    );
}

#[test]
fn data_to_string_removes_objects() {
    let data = json!({"a": {"_object": 1, "b": [{"_object": 2, "c": "é"}]}});
    assert_eq!(data_to_string(&data), r#"{"a":{"b":[{"c":"é"}]}}"#);
    assert_eq!(remove_object(&json!([1, "x"])), json!([1, "x"]));
}

#[test]
fn get_from_data_by_name() {
    let data = json!({"handle": "H1", "gramps_id": "I1"});
    assert_eq!(
        JsonSerializer::get_from_data_by_name(&data, "handle").unwrap(),
        "H1"
    );
    assert!(JsonSerializer::get_from_data_by_name(&data, "gramps_id").is_err());
}

#[test]
fn objects_round_trip() {
    let person = Person {
        gramps_id: Some("I0001".into()),
        ..Person::default()
    };
    let string = JsonSerializer::object_to_string(&person);
    let data = JsonSerializer::string_to_data(&string).unwrap();
    assert_eq!(data, JsonSerializer::object_to_data(&person));
    assert_eq!(JsonSerializer::data_to_string(&data), string);
    let object = JsonSerializer::string_to_object(&string).unwrap();
    assert_eq!(object.get_object_state(), data);
    assert_eq!(
        JsonSerializer::data_to_object(&data).unwrap().class_name(),
        "Person"
    );
}
