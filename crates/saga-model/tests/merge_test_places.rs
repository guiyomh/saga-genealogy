//! Port of the classes of gramps/gen/lib/test/merge_test.py for the place and address group: `PrivacyCheck`, `UrlCheck`, `UrlBaseCheck`, `AddressCheck` and `AddressBaseCheck`, with the mixed-in `PrivacyBaseTest`, `NoteBaseTest` and `UrlBaseTest`.
//!
//! `AddressCheck.test_citation_merge` (`CitationBaseTest`) adds `citation.handle` of a new `Citation`, which is `None` in Gramps; Saga handle lists hold strings, so it adds the empty handle, which plays the same part. `UrlBaseTest` is mixed only into `RepoCheck`, which waits for `Repository`; its body is ported here on a minimal `UrlBase` object.

use saga_date::Date;
use saga_model::baseobj::{BaseObject, Equivalence};
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::locationbase::LocationBase;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::urlbase::UrlBase;
use saga_model::{Address, AddressBase, Url, UrlType};
use serde_json::Value;

use Equivalence::{Different, Equal, Identical};

/// A bare `AddressBase` or `UrlBase`, as the Gramps tests instantiate the mixins.
#[derive(Default, Clone)]
struct Holder {
    urls: Vec<Url>,
    address_list: Vec<Address>,
}

impl UrlBase for Holder {
    fn urls(&self) -> &Vec<Url> {
        &self.urls
    }
    fn urls_mut(&mut self) -> &mut Vec<Url> {
        &mut self.urls
    }
}

impl AddressBase for Holder {
    fn address_list(&self) -> &Vec<Address> {
        &self.address_list
    }
    fn address_list_mut(&mut self) -> &mut Vec<Address> {
        &mut self.address_list
    }
}

fn url_list(h: &Holder) -> Value {
    h.serialize_urls()
}

fn address_list(h: &Holder) -> Value {
    h.serialize_addresses()
}

mod privacy_check {
    use super::*;

    #[derive(Default)]
    struct Privacy(bool);

    impl PrivacyBase for Privacy {
        fn private(&self) -> bool {
            self.0
        }
        fn private_mut(&mut self) -> &mut bool {
            &mut self.0
        }
    }

    #[test]
    fn test_privacy() {
        let known_values = [
            (false, false, false),
            (true, false, true),
            (false, true, true),
            (true, true, true),
        ];
        let mut phoenix = Privacy::default();
        let mut titanic = Privacy::default();
        for (value1, value2, value_merge) in known_values {
            phoenix.set_privacy(value1);
            titanic.set_privacy(value2);
            phoenix.merge_privacy(&titanic);
            assert_eq!(phoenix.get_privacy(), value_merge);
        }
    }
}

mod url_check {
    use super::*;

    struct Fixture {
        phoenix: Url,
        titanic: Url,
        ref_obj: Url,
    }

    fn set_up() -> Fixture {
        let mut phoenix = Url::new();
        phoenix.set_path("http://example1.com".into());
        phoenix.set_description("hello world".into());
        phoenix.set_type(UrlType::WebHome);
        let titanic = phoenix.clone();
        let ref_obj = phoenix.clone();
        Fixture {
            phoenix,
            titanic,
            ref_obj,
        }
    }

    #[test]
    fn test_path_equivalence() {
        let mut f = set_up();
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Identical);
        f.titanic.set_path("http://example2.com".into());
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Different);
    }

    #[test]
    fn test_type_equivalence() {
        let mut f = set_up();
        f.titanic.set_type(UrlType::Unknown);
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Different);
    }

    #[test]
    fn test_desc_equivalence() {
        let mut f = set_up();
        f.titanic.set_description("goodby".into());
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let mut f = set_up();
        f.titanic.set_privacy(true);
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Equal);
    }

    #[test]
    fn test_merge_path() {
        let mut f = set_up();
        f.titanic.set_path("example2.com".into());
        f.phoenix.merge(&f.titanic);
        assert!(f.phoenix.is_equal(&f.ref_obj));
    }

    /// `PrivacyBaseTest.test_privacy_merge`.
    #[test]
    fn test_privacy_merge() {
        let mut f = set_up();
        assert_eq!(f.phoenix.serialize(), f.titanic.serialize());
        f.titanic.set_privacy(true);
        f.ref_obj.set_privacy(true);
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }
}

mod url_base_check {
    use super::*;

    fn set_up() -> (Holder, Holder) {
        let mut phoenix = Holder::default();
        let titanic = Holder::default();
        let mut url = Url::new();
        url.set_path("example.com".into());
        phoenix.add_url(url);
        (phoenix, titanic)
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic) = set_up();
        let ref_url_list = phoenix.clone();
        let mut url = Url::new();
        url.set_path("example.com".into());
        titanic.add_url(url);
        phoenix.merge_url_list(&titanic);
        assert_eq!(url_list(&phoenix), url_list(&ref_url_list));
    }

    #[test]
    fn test_equal() {
        let (mut phoenix, mut titanic) = set_up();
        let mut ref_url_list = phoenix.clone();
        ref_url_list.urls_mut()[0].set_privacy(true);
        let mut url = Url::new();
        url.set_path("example.com".into());
        url.set_privacy(true);
        titanic.add_url(url);
        phoenix.merge_url_list(&titanic);
        assert_eq!(url_list(&phoenix), url_list(&ref_url_list));
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic) = set_up();
        let mut ref_url_list = phoenix.clone();
        let mut url = Url::new();
        url.set_path("other.com".into());
        ref_url_list.add_url(url.clone());
        titanic.add_url(url);
        phoenix.merge_url_list(&titanic);
        assert_eq!(url_list(&phoenix), url_list(&ref_url_list));
    }
}

/// `UrlBaseTest.test_url_merge`, which Gramps mixes into `RepoCheck`, on a bare `UrlBase`.
mod url_base_test {
    use super::*;

    #[test]
    fn test_url_merge() {
        let mut phoenix = Holder::default();
        let mut titanic = Holder::default();
        let mut ref_obj = Holder::default();
        let mut url = Url::new();
        url.set_path("http://example.com".into());
        titanic.add_url(url.clone());
        ref_obj.add_url(url);
        phoenix.merge_url_list(&titanic);
        assert_eq!(url_list(&phoenix), url_list(&ref_obj));
    }
}

mod address_check {
    use super::*;

    struct Fixture {
        phoenix: Address,
        titanic: Address,
        ref_obj: Address,
    }

    fn set_up() -> Fixture {
        let mut phoenix = Address::new();
        phoenix.set_city("Amsterdam".into());
        let titanic = phoenix.clone();
        let ref_obj = phoenix.clone();
        Fixture {
            phoenix,
            titanic,
            ref_obj,
        }
    }

    #[test]
    fn test_citation_merge() {
        let mut f = set_up();
        let mut citation = Citation::new();
        citation.set_reference_handle(Some("123456".to_owned()));
        citation.set_page("p.10".to_owned());
        let handle = citation.handle.clone().unwrap_or_default();
        f.titanic.add_citation(handle.clone());
        f.ref_obj.add_citation(handle);
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_location_equivalence() {
        let mut f = set_up();
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Identical);
        f.titanic.set_city("Rotterdam".into());
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Different);
    }

    #[test]
    fn test_date_equivalence() {
        let mut f = set_up();
        let mut date = Date::new();
        date.set_yr_mon_day(1999, 12, 5, None).unwrap();
        saga_model::datebase::DateBase::set_date_object(&mut f.titanic, date);
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let mut f = set_up();
        f.titanic.set_privacy(true);
        assert_eq!(f.phoenix.is_equivalent(&f.titanic), Equal);
    }

    #[test]
    fn test_location_merge() {
        let mut f = set_up();
        f.titanic.set_city("Rotterdam".into());
        f.phoenix.merge(&f.titanic);
        assert!(f.phoenix.is_equal(&f.ref_obj));
    }

    /// `PrivacyBaseTest.test_privacy_merge`.
    #[test]
    fn test_privacy_merge() {
        let mut f = set_up();
        assert_eq!(f.phoenix.serialize(), f.titanic.serialize());
        f.titanic.set_privacy(true);
        f.ref_obj.set_privacy(true);
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    /// `NoteBaseTest.test_note_merge`.
    #[test]
    fn test_note_merge() {
        let mut f = set_up();
        let note_handle = "123456";
        f.titanic.add_note(note_handle.into());
        f.ref_obj.add_note(note_handle.into());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }
}

mod address_base_check {
    use super::*;

    fn set_up() -> (Holder, Holder, Holder) {
        let mut phoenix = Holder::default();
        let titanic = Holder::default();
        let ref_list = Holder::default();
        let mut address = Address::new();
        address.set_city("Amsterdam".into());
        phoenix.add_address(address);
        (phoenix, titanic, ref_list)
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mut address = Address::new();
        address.set_city("Amsterdam".into());
        ref_list.add_address(address.clone());
        titanic.add_address(address);
        phoenix.merge_address_list(&titanic);
        assert_eq!(address_list(&phoenix), address_list(&ref_list));
    }

    #[test]
    fn test_equal() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let note_handle = "123456";
        let mut address = Address::new();
        address.set_city("Amsterdam".into());
        address.add_note(note_handle.into());
        titanic.add_address(address.clone());
        ref_list.add_address(address);
        phoenix.merge_address_list(&titanic);
        assert_eq!(address_list(&phoenix), address_list(&ref_list));
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic, _) = set_up();
        let mut address = Address::new();
        address.set_country("Netherlands".into());
        titanic.add_address(address.clone());
        let mut ref_list = phoenix.clone();
        ref_list.add_address(address);
        phoenix.merge_address_list(&titanic);
        assert_eq!(address_list(&phoenix), address_list(&ref_list));
    }
}
