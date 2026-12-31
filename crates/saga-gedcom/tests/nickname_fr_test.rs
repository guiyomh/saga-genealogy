//! The kind of a fact written in English by an export, read by a Saga in French. A test binary of its own: it changes the process translation.

use std::collections::BTreeMap;

use saga_calc::sagalocale::SagaLocale;
use saga_db::DbGeneric;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};
use saga_model::attrtype::AttributeType;
use saga_model::sagatype::SagaType;

#[test]
fn a_nickname_in_english_or_in_french_is_a_nickname() {
    let vars: BTreeMap<String, String> = [("LANG".to_owned(), "fr_FR.UTF-8".to_owned())].into();
    saga_i18n::set_glocale(SagaLocale::from_vars(&vars).translation);
    let french = AttributeType::from_value(AttributeType::NICKNAME).string();
    assert_ne!(french, "Nickname");
    let text = format!(
        "0 HEAD\n1 SOUR Test\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n0 @I1@ INDI\n1 NAME A /B/\n1 FACT Lili\n2 TYPE Nickname\n2 _PRIV Y\n1 FACT Lilou\n2 TYPE {french}\n1 FACT x\n2 TYPE Something else\n0 TRLR\n"
    );
    let file = std::env::temp_dir().join(format!("saga-nick-fr-{}.ged", std::process::id()));
    std::fs::write(&file, text).unwrap();
    let mut db = DbGeneric::new();
    import_data_with(&mut db, &file.to_string_lossy(), GedcomOptions::default());
    std::fs::remove_file(&file).unwrap();
    let person = db.iter_people().next().unwrap().unwrap();
    let kinds: Vec<i32> = person
        .attribute_list
        .iter()
        .map(|a| a.r#type.value())
        .collect();
    let expected = [
        AttributeType::NICKNAME,
        AttributeType::NICKNAME,
        AttributeType::CUSTOM,
    ];
    assert_eq!(kinds, expected);
}
