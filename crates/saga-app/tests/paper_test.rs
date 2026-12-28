//! The paper a report starts with (`saga_app::reports::model::ExportChoice::of`): Gramps' first paper is Letter (`preferences.paper-preference` of gramps/gen/config.py); Saga starts with A4 until a paper is chosen.

mod common;

use common::{TempDir, example_db};
use saga_app::reports::model::{self as reports, Active, ExportChoice, ReportForm};

#[test]
fn a_report_starts_on_a4_until_a_paper_is_chosen() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let dir = TempDir::new("paper");
    let file = dir
        .file("report_options.xml")
        .to_string_lossy()
        .into_owned();
    let pdata = reports::report("ancestor_report").unwrap();
    let form = ReportForm::open(&db, pdata, &Active::default(), &file).unwrap();
    assert_eq!(
        form.options.handler.as_ref().unwrap().paper_name,
        "Letter",
        "Gramps' first paper"
    );
    assert!(!saga_app::preferences::settings::paper_chosen());
    assert_eq!(ExportChoice::of(&form).paper, "A4");
    // Once a paper is chosen, the last paper of the report is kept, Letter too.
    saga_app::preferences::settings::set_paper_chosen(true);
    assert_eq!(ExportChoice::of(&form).paper, "Letter");
    saga_app::preferences::settings::set_paper_chosen(false);
    assert_eq!(ExportChoice::of(&form).paper, "A4");
}
