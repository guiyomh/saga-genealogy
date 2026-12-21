//! Port of the gramps/gen/lib/test/merge_test.py classes for `Surname`, `SurnameBase`, `Name`, `LdsOrd`, `LdsOrdBase` and `ChildRef`: `SurnameCheck`, `SurnameBaseCheck`, `NameCheck`, `LdsordCheck`, `LdsordBaseCheck` and `ChildRefCheck`, one module each, with the mixed-in `PrivacyBaseTest`, `NoteBaseTest` and `CitationBaseTest` (`test_privacy_merge`, `test_note_merge`, `test_citation_merge`).
//!
//! `CitationBaseTest` adds `citation.handle` of a new `Citation`, which is `None` in Gramps; Saga handle lists hold strings, so it adds the empty handle, which plays the same part.

use saga_date::Date;
use saga_model::baseobj::{BaseObject, Equivalence};
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::ldsord::LdsOrd;
use saga_model::ldsordbase::LdsOrdBase;
use saga_model::name::Name;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

const DIFFERENT: Equivalence = Equivalence::Different;
const EQUAL: Equivalence = Equivalence::Equal;
const IDENTICAL: Equivalence = Equivalence::Identical;

/// `PrivacyBaseTest.test_privacy_merge`, `NoteBaseTest.test_note_merge` and `CitationBaseTest.test_citation_merge` for a class with `merge`.
macro_rules! privacy_and_note_tests {
    () => {
        #[test]
        fn test_privacy_merge() {
            let (mut phoenix, mut titanic, mut ref_obj) = set_up();
            assert_eq!(phoenix.serialize(), titanic.serialize());
            titanic.set_privacy(true);
            ref_obj.set_privacy(true);
            phoenix.merge(&titanic);
            assert_eq!(phoenix.serialize(), ref_obj.serialize());
        }

        #[test]
        fn test_note_merge() {
            let (mut phoenix, mut titanic, mut ref_obj) = set_up();
            let note_handle = "123456".to_owned();
            titanic.add_note(note_handle.clone());
            ref_obj.add_note(note_handle);
            phoenix.merge(&titanic);
            assert_eq!(phoenix.serialize(), ref_obj.serialize());
        }

        #[test]
        fn test_citation_merge() {
            let (mut phoenix, mut titanic, mut ref_obj) = set_up();
            let mut citation = Citation::new();
            citation.set_reference_handle(Some("123456".to_owned()));
            citation.set_page("p.10".to_owned());
            let handle = citation.handle.clone().unwrap_or_default();
            titanic.add_citation(handle.clone());
            ref_obj.add_citation(handle);
            phoenix.merge(&titanic);
            assert_eq!(phoenix.serialize(), ref_obj.serialize());
        }
    };
}

fn date_1999_12_5() -> Date {
    let mut date = Date::new();
    date.set_yr_mon_day(1999, 12, 5, None).expect("valid date");
    date
}

#[derive(Default)]
struct SurnameHolder {
    surname_list: Vec<Surname>,
}

impl SurnameBase for SurnameHolder {
    fn surname_list(&self) -> &Vec<Surname> {
        &self.surname_list
    }
    fn surname_list_mut(&mut self) -> &mut Vec<Surname> {
        &mut self.surname_list
    }
}

#[derive(Default)]
struct LdsOrdHolder {
    lds_ord_list: Vec<LdsOrd>,
}

impl LdsOrdBase for LdsOrdHolder {
    fn lds_ord_list(&self) -> &Vec<LdsOrd> {
        &self.lds_ord_list
    }
    fn lds_ord_list_mut(&mut self) -> &mut Vec<LdsOrd> {
        &mut self.lds_ord_list
    }
}

mod child_ref_check {
    use super::*;

    fn unknown_child_ref() -> ChildRef {
        let mut r = ChildRef::new();
        r.set_reference_handle(Some("123456".to_owned()));
        r.set_father_relation(ChildRefType::from_value(ChildRefType::UNKNOWN));
        r.set_mother_relation(ChildRefType::from_value(ChildRefType::UNKNOWN));
        r
    }

    fn set_up() -> (ChildRef, ChildRef, ChildRef) {
        (
            unknown_child_ref(),
            unknown_child_ref(),
            unknown_child_ref(),
        )
    }

    privacy_and_note_tests!();

    #[test]
    fn test_handle_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), IDENTICAL);
        titanic.set_reference_handle(Some("654321".to_owned()));
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), EQUAL);
    }

    #[test]
    fn test_mrel_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.set_mother_relation(ChildRefType::from_value(ChildRefType::BIRTH));
        ref_obj.set_mother_relation(ChildRefType::from_value(ChildRefType::BIRTH));
        phoenix.merge(&titanic);
        assert!(phoenix.is_equal(&ref_obj));
    }

    #[test]
    fn test_frel_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.set_father_relation(ChildRefType::from_value(ChildRefType::ADOPTED));
        ref_obj.set_father_relation(ChildRefType::from_value(ChildRefType::ADOPTED));
        phoenix.merge(&titanic);
        assert!(phoenix.is_equal(&ref_obj));
    }
}

mod ldsord_check {
    use super::*;

    fn set_up() -> (LdsOrd, LdsOrd, LdsOrd) {
        let mut phoenix = LdsOrd::new();
        phoenix.set_temple("London, England");
        let titanic = phoenix.clone();
        let ref_obj = phoenix.clone();
        (phoenix, titanic, ref_obj)
    }

    privacy_and_note_tests!();

    #[test]
    fn test_type_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), IDENTICAL);
        titanic.set_type(LdsOrd::CONFIRMATION);
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_date_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_date_object(date_1999_12_5());
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_temple_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_temple("Baton Rouge, Louisiana");
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_status_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_status(LdsOrd::STATUS_CLEARED);
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_famc_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_family_handle(Some("F1".to_owned()));
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), EQUAL);
    }
}

mod ldsord_base_check {
    use super::*;

    fn london() -> LdsOrd {
        let mut ldsord = LdsOrd::new();
        ldsord.set_temple("London, England");
        ldsord
    }

    fn set_up() -> (LdsOrdHolder, LdsOrdHolder, LdsOrdHolder) {
        let mut phoenix = LdsOrdHolder::default();
        phoenix.add_lds_ord(london());
        (phoenix, LdsOrdHolder::default(), LdsOrdHolder::default())
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        titanic.add_lds_ord(london());
        ref_list.add_lds_ord(london());
        phoenix.merge_lds_ord_list(&titanic);
        assert_eq!(
            phoenix.serialize_lds_ord_list(),
            ref_list.serialize_lds_ord_list()
        );
    }

    #[test]
    fn test_equal() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mut ldsord = london();
        ldsord.set_privacy(true);
        titanic.add_lds_ord(ldsord.clone());
        ref_list.add_lds_ord(ldsord);
        phoenix.merge_lds_ord_list(&titanic);
        assert_eq!(
            phoenix.serialize_lds_ord_list(),
            ref_list.serialize_lds_ord_list()
        );
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic, _) = set_up();
        let mut ldsord = LdsOrd::new();
        ldsord.set_temple("Baton Rouge, Louisiana");
        titanic.add_lds_ord(ldsord.clone());
        let mut ref_list = LdsOrdHolder {
            lds_ord_list: phoenix.lds_ord_list.clone(),
        };
        ref_list.add_lds_ord(ldsord);
        phoenix.merge_lds_ord_list(&titanic);
        assert_eq!(
            phoenix.serialize_lds_ord_list(),
            ref_list.serialize_lds_ord_list()
        );
    }
}

mod name_check {
    use super::*;

    fn set_up() -> (Name, Name, Name) {
        let mut phoenix = Name::new();
        phoenix.set_first_name("Willem");
        let mut surname = Surname::new();
        surname.set_surname("Oranje");
        phoenix.add_surname(surname);
        let titanic = phoenix.clone();
        let ref_obj = phoenix.clone();
        (phoenix, titanic, ref_obj)
    }

    privacy_and_note_tests!();

    #[test]
    fn test_datalist_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), IDENTICAL);
        titanic.set_first_name("Maurits");
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_date_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_date_object(date_1999_12_5());
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_surname_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        let mut surname = Surname::new();
        surname.set_surname("Nassau");
        titanic.add_surname(surname);
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), EQUAL);
    }
}

mod surname_check {
    use super::*;

    fn set_up() -> (Surname, Surname) {
        let mut phoenix = Surname::new();
        phoenix.set_prefix("van");
        let titanic = phoenix.clone();
        (phoenix, titanic)
    }

    #[test]
    fn test_datalist_equivalence() {
        let (phoenix, mut titanic) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), IDENTICAL);
        titanic.set_prefix("von");
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }

    #[test]
    fn test_primary_equivalence() {
        let (phoenix, mut titanic) = set_up();
        titanic.set_primary(false);
        assert_eq!(phoenix.is_equivalent(&titanic), DIFFERENT);
    }
}

mod surname_base_check {
    use super::*;

    fn surname(text: &str) -> Surname {
        let mut s = Surname::new();
        s.set_surname(text);
        s
    }

    fn set_up() -> (SurnameHolder, SurnameHolder, SurnameHolder) {
        let mut phoenix = SurnameHolder::default();
        phoenix.add_surname(surname("Oranje"));
        (phoenix, SurnameHolder::default(), SurnameHolder::default())
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        ref_list.add_surname(surname("Oranje"));
        titanic.add_surname(surname("Oranje"));
        phoenix.merge_surname_list(&titanic);
        assert_eq!(
            phoenix.serialize_surname_list(),
            ref_list.serialize_surname_list()
        );
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic, _) = set_up();
        titanic.add_surname(surname("Biesterfelt"));
        let mut ref_list = SurnameHolder {
            surname_list: phoenix.surname_list.clone(),
        };
        ref_list.add_surname(surname("Biesterfelt"));
        phoenix.merge_surname_list(&titanic);
        assert_eq!(
            phoenix.serialize_surname_list(),
            ref_list.serialize_surname_list()
        );
    }
}
