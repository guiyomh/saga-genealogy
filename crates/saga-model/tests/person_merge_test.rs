//! Port of the gramps/gen/lib/test/merge_test.py class `PersonCheck`, with the mixin tests it uses (`PrivacyBaseTest`, `MediaBaseTest`, `AttrBaseTest`, `NoteBaseTest`).
//!
//! `CitationBaseTest.test_citation_merge` adds the handle of a new `Citation`, `None` in Gramps and the empty handle here. Gramps passes the integer 10 to `Attribute.set_value`; Saga takes the string "10".

mod person_check {
    use saga_model::address::Address;
    use saga_model::addressbase::AddressBase;
    use saga_model::attrbase::AttributeRootBase;
    use saga_model::attribute::{Attribute, AttributeRoot};
    use saga_model::baseobj::BaseObject;
    use saga_model::citation::Citation;
    use saga_model::citationbase::CitationBase;
    use saga_model::eventbase::EventBase;
    use saga_model::eventref::EventRef;
    use saga_model::ldsord::LdsOrd;
    use saga_model::ldsordbase::LdsOrdBase;
    use saga_model::locationbase::LocationBase;
    use saga_model::mediabase::MediaBase;
    use saga_model::mediaref::MediaRef;
    use saga_model::name::Name;
    use saga_model::notebase::NoteBase;
    use saga_model::person::Person;
    use saga_model::personref::PersonRef;
    use saga_model::primaryobj::BasicPrimaryObject;
    use saga_model::privacybase::PrivacyBase;
    use saga_model::refbase::RefBase;
    use saga_model::{AttributeType, GrampsType};

    /// `Citation()` with a reference and a page, as the Gramps tests build it; its handle is `None` in Gramps, the empty handle here (handle lists hold strings), as in `sources_merge_test.rs`.
    fn citation_handle(source: &str, page: &str) -> String {
        let mut citation = Citation::new();
        citation.set_reference_handle(Some(source.to_owned()));
        if !page.is_empty() {
            citation.set_page(page.to_owned());
        }
        citation.handle.clone().unwrap_or_default()
    }

    fn adam() -> Name {
        let mut name = Name::default();
        name.set_first_name("Adam");
        name
    }

    /// `setUp`: three persons named Adam.
    fn set_up() -> (Person, Person, Person) {
        let mut phoenix = Person::new();
        phoenix.set_primary_name(adam());
        let mut titanic = Person::new();
        titanic.set_primary_name(adam());
        let mut ref_obj = Person::new();
        ref_obj.set_primary_name(adam());
        (phoenix, titanic, ref_obj)
    }

    fn event_ref(handle: &str) -> EventRef {
        let mut evtref = EventRef::new();
        evtref.set_reference_handle(Some(handle.to_owned()));
        evtref
    }

    fn person_ref(handle: &str) -> PersonRef {
        let mut personref = PersonRef::new();
        personref.set_reference_handle(Some(handle.to_owned()));
        personref
    }

    fn named(first_name: &str) -> Name {
        let mut name = Name::default();
        name.set_first_name(first_name);
        name
    }

    // PrivacyBaseTest

    #[test]
    fn test_privacy_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        assert_eq!(phoenix.serialize(), titanic.serialize());
        titanic.set_privacy(true);
        ref_obj.set_privacy(true);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    // MediaBaseTest

    #[test]
    fn test_media_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut mediaref = MediaRef::new();
        mediaref.set_reference_handle(Some("123456".to_owned()));
        titanic.add_media_reference(mediaref.clone());
        ref_obj.add_media_reference(mediaref);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    // AttrBaseTest

    #[test]
    fn test_attribute_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut attr = Attribute::new();
        attr.set_type(AttributeType::from_value(AttributeType::AGE));
        attr.set_value("10".to_owned());
        titanic.add_attribute(attr.clone());
        ref_obj.add_attribute(attr);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    // NoteBaseTest

    #[test]
    fn test_note_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.add_note("123456".to_owned());
        ref_obj.add_note("123456".to_owned());
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_citation_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let handle = citation_handle("123456", "p.10");
        titanic.add_citation(handle.clone());
        ref_obj.add_citation(handle);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    // PersonCheck

    #[test]
    fn test_replace_eventhandle_nonew() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        ref_obj.add_event_ref(event_ref("654321"));
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_eventhandle_identical() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("654321"));
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_eventhandle_equal() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut evtref3 = event_ref("654321");
        evtref3.set_privacy(true);
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        phoenix.add_event_ref(evtref3.clone());
        ref_obj.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(evtref3);
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_eventhandle_different() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("234567"));
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_birth_lower() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("654321"));
        phoenix.birth_ref_index = 2;
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.birth_ref_index = 1;
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_birth_minusone() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("654321"));
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.birth_ref_index = 1;
        // Gramps adds the same `EventRef` object to both persons, so the replacement in phoenix also points ref_obj's reference at 654321.
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.birth_ref_index = -1;
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_death_lower() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("654321"));
        phoenix.death_ref_index = 2;
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.death_ref_index = 1;
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_death_minusone() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("654321"));
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.death_ref_index = 1;
        // Gramps adds the same `EventRef` object to both persons, so the replacement in phoenix also points ref_obj's reference at 654321.
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.death_ref_index = -1;
        phoenix.replace_handle_reference_other("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_personhandle_nonew() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_person_ref(person_ref("123456"));
        ref_obj.add_person_ref(person_ref("654321"));
        phoenix.replace_handle_reference_other("Person", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_personhandle_identical() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_person_ref(person_ref("123456"));
        phoenix.add_person_ref(person_ref("234567"));
        phoenix.add_person_ref(person_ref("654321"));
        ref_obj.add_person_ref(person_ref("234567"));
        ref_obj.add_person_ref(person_ref("654321"));
        phoenix.replace_handle_reference_other("Person", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_personhandle_equal() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut personref = person_ref("123456");
        personref.set_privacy(true);
        let mut personref4 = person_ref("654321");
        personref4.set_privacy(true);
        phoenix.add_person_ref(personref);
        phoenix.add_person_ref(person_ref("234567"));
        phoenix.add_person_ref(person_ref("654321"));
        ref_obj.add_person_ref(person_ref("234567"));
        ref_obj.add_person_ref(personref4);
        phoenix.replace_handle_reference_other("Person", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_personhandle_different() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_person_ref(person_ref("123456"));
        phoenix.add_person_ref(person_ref("234567"));
        ref_obj.add_person_ref(person_ref("654321"));
        ref_obj.add_person_ref(person_ref("234567"));
        phoenix.replace_handle_reference_other("Person", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_primaryname() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.set_primary_name(named("Abel"));
        ref_obj.add_alternate_name(named("Abel"));
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_altname() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.add_alternate_name(named("Abel"));
        ref_obj.add_alternate_name(named("Abel"));
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_eventref() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.add_event_ref(event_ref("123456"));
        ref_obj.add_event_ref(event_ref("123456"));
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_ldsord() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut ldsord = LdsOrd::default();
        ldsord.set_type(LdsOrd::BAPTISM);
        titanic.add_lds_ord(ldsord.clone());
        ref_obj.add_lds_ord(ldsord);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_address() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut address = Address::new();
        address.set_city("The Hague".to_owned());
        titanic.add_address(address.clone());
        ref_obj.add_address(address);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_person_personref() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        titanic.add_person_ref(person_ref("123456"));
        ref_obj.add_person_ref(person_ref("123456"));
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_altname_identical() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_alternate_name(named("Abel"));
        titanic.add_alternate_name(named("Abel"));
        ref_obj.add_alternate_name(named("Abel"));
        phoenix.merge_alternate_names(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_altname_equal() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut name2 = named("Abel");
        name2.set_privacy(true);
        phoenix.add_alternate_name(named("Abel"));
        titanic.add_alternate_name(name2.clone());
        ref_obj.add_alternate_name(name2);
        phoenix.merge_alternate_names(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_altname_different() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_alternate_name(named("Abel"));
        titanic.add_alternate_name(named("Cain"));
        ref_obj.add_alternate_name(named("Abel"));
        ref_obj.add_alternate_name(named("Cain"));
        phoenix.merge_alternate_names(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventrefs_identical() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        titanic.add_event_ref(event_ref("123456"));
        ref_obj.add_event_ref(event_ref("123456"));
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventrefs_equal() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut evtref2 = event_ref("123456");
        evtref2.set_privacy(true);
        phoenix.add_event_ref(event_ref("123456"));
        titanic.add_event_ref(evtref2.clone());
        ref_obj.add_event_ref(evtref2);
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventrefs_different() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        titanic.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("123456"));
        ref_obj.add_event_ref(event_ref("234567"));
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventrefs_birthref() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("234567"));
        titanic.add_event_ref(event_ref("123456"));
        titanic.birth_ref_index = 0;
        ref_obj.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("123456"));
        ref_obj.birth_ref_index = 1;
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventrefs_deathref() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("234567"));
        titanic.add_event_ref(event_ref("123456"));
        titanic.death_ref_index = 0;
        ref_obj.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("123456"));
        ref_obj.death_ref_index = 1;
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_personrefs_identical() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_person_ref(person_ref("123456"));
        titanic.add_person_ref(person_ref("123456"));
        ref_obj.add_person_ref(person_ref("123456"));
        phoenix.merge_person_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_personrefs_equal() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut personref2 = person_ref("123456");
        personref2.set_privacy(true);
        phoenix.add_person_ref(person_ref("123456"));
        titanic.add_person_ref(personref2.clone());
        ref_obj.add_person_ref(personref2);
        phoenix.merge_person_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_personrefs_different() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_person_ref(person_ref("123456"));
        titanic.add_person_ref(person_ref("234567"));
        ref_obj.add_person_ref(person_ref("123456"));
        ref_obj.add_person_ref(person_ref("234567"));
        phoenix.merge_person_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }
}
