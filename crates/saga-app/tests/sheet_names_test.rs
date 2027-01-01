//! The lines of the names on a person's sheet, in French (the language is of the whole process).

mod common;

use common::example_db;
use saga_app::person::sheet::model::PersonSheet;
use saga_model::SagaType;
use saga_model::nametype::NameType;

/// The name of the title has a line once a source says something of it, and a married name is called so without the explanation that the form gives.
#[test]
fn what_the_line_of_a_name_says() {
    saga_app::i18n::init_language("fr_FR");
    let mut db = example_db();
    let home = db.get_default_handle().unwrap();
    let citation = db.iter_citations().next().unwrap().unwrap().handle.unwrap();
    for (sources, kind, listed, text) in [
        (vec![], NameType::BIRTH, false, "Nom de naissance"),
        (vec![citation], NameType::BIRTH, true, "Nom de naissance"),
        (vec![], NameType::MARRIED, true, "Nom marital"),
    ] {
        let mut person = db.get_person_from_handle(&home).unwrap();
        let name = &mut person.primary_name;
        name.date = saga_date::date::Date::new();
        name.citation_list = sources;
        name.set_type(NameType::from_value(kind));
        saga_usecases::edit::save_person(&mut db, &mut person).unwrap();
        let sheet = PersonSheet::build(&db, &home).unwrap();
        assert_eq!(sheet.names[0].listed, listed);
        assert_eq!(sheet.names[0].type_name, text);
    }
}
