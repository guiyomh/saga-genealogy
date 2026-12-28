//! The language of the reports (`saga_app::i18n::init_language`, `saga_calc::sagalocale::set_saga_locale`): a report whose translation is "Default" is written in the language of the interface, as Gramps' are in the language it runs in, and its footer names Saga. In its own test binary, since the process locale is set once.

mod common;

use common::{TempDir, example_db};
use saga_app::reports::model::{self as reports, Active, ReportForm};
use saga_reports::docgen::DocFormat;

#[test]
fn a_default_report_speaks_the_interface_language() {
    saga_app::i18n::init_language("fr_FR");
    let dir = TempDir::new("reports-language");
    let db = example_db();
    let options = dir
        .file("report_options.xml")
        .to_string_lossy()
        .into_owned();
    let mut form = ReportForm::open(
        &db,
        reports::report("birthday_report").unwrap(),
        &Active::default(),
        &options,
    )
    .unwrap();
    assert_eq!(
        form.option("trans").unwrap().get_value().py_str(),
        "default"
    );
    let file = dir.file("birthday.txt");
    let mut choice = reports::ExportChoice::of(&form);
    choice.format = DocFormat::Txt;
    form.export(&db, &choice, &file.to_string_lossy()).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("Birthday and Anniversary Report"), "{text}");
    assert!(text.contains("Saga"), "{text}");
    assert!(
        !text.contains("Gramps") && !text.contains("gramps-project"),
        "{text}"
    );
}
