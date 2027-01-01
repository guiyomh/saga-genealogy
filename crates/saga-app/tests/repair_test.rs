//! What "Repair the tree" tells (`saga_app::tools::repair`), in French: a file of its own, since a process keeps its language.

use saga_app::tools::repair;
use saga_calc::tool::check::{Checked, Finding, Problem};
use saga_db::dbconst::ObjKey;

/// Every problem of the engine has its verification in the list, and its words in French.
#[test]
fn every_problem_is_told() {
    saga_app::i18n::init_language("fr_FR");
    let family = || "Moreau, Paul (F0001)".to_owned();
    let mut problems = vec![
        Problem::ParentMissing,
        Problem::ParentUnaware(family()),
        Problem::ChildMissing,
        Problem::ChildIsParent(family()),
        Problem::ChildUnaware(family()),
        Problem::ChildTwice,
        Problem::ParentsTwice,
        Problem::FamilyMissing,
        Problem::FamilyUnaware(family()),
        Problem::CoupleTwice(family()),
        Problem::ParentsSwapped,
        Problem::EmptyFamily,
        Problem::EmptyRecord,
        Problem::SameId("I0099".to_owned()),
        Problem::BirthType("Décès".to_owned()),
        Problem::DeathType("Naissance".to_owned()),
        Problem::RoleTwice,
        Problem::NameFormat,
        Problem::NoteLink,
        Problem::PlaceNames,
        Problem::ControlCharacters,
        Problem::FileMissing,
        Problem::FileChanged,
    ];
    problems.extend(saga_db::dbconst::ALL_KEYS.map(Problem::RecordMissing));
    let checked = Checked {
        findings: problems
            .into_iter()
            .map(|problem| Finding {
                problem,
                record: Some((ObjKey::Person, "H1".to_owned())),
                name: "Moreau, Anne".to_owned(),
                saga_id: "I0001".to_owned(),
            })
            .collect(),
        bad_reference_map: false,
        text: String::new(),
    };
    assert_eq!(repair::found(&checked).len(), repair::count());
    let french = [
        "le ", "la ", "les ", "un ", "une ", "elle ", "il ", "ils ", "cette ", "ce ", "son ",
        "sa ", "l'",
    ];
    for finding in &checked.findings {
        for text in [
            repair::wrong(finding),
            repair::remedy(finding, false),
            repair::remedy(finding, true),
        ] {
            let lower = text.to_lowercase();
            assert!(french.iter().any(|w| lower.contains(w)), "{text}");
            assert!(!text.contains("%s"), "{text}");
        }
    }
    assert_eq!(repair::title(&checked.findings[0]), "Moreau, Anne (I0001)");
    assert_eq!(
        repair::account(&checked)
            .split_once('\n')
            .map(|(first, _)| first),
        Some("32 corrections faites")
    );
}
