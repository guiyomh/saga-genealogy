//! Port of the gramps/gen/lib/test/merge_test.py classes `PlaceCheck` and `RepoCheck`, with the mixin tests they use (`PrivacyBaseTest`, `MediaBaseTest`, `UrlBaseTest`, `NoteBaseTest`).
//!
//! `PlaceCheck.test_citation_merge` (`CitationBaseTest`) and `RepoCheck.test_replace` add the handles of new `Citation`s, `None` in Gramps and the empty handle here (formerly waiting for `Citation`, a primary object of another group). Both use `Citation().handle`, which is `None`, so Gramps adds `None` to the citation lists.

use saga_model::address::Address;
use saga_model::addressbase::AddressBase;
use saga_model::citation::Citation;
use saga_model::citationbase::{CitationBase, IndirectCitationBase};
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::place::Place;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::repo::Repository;
use saga_model::urlbase::UrlBase;
use saga_model::{BaseObject, GrampsType, LocationBase, PlaceName, PlaceType, RepositoryType, Url};

/// `Citation()` with a reference and a page, as the Gramps tests build it; its handle is `None` in Gramps, the empty handle here (handle lists hold strings), as in `sources_merge_test.rs`.
fn citation_handle(source: &str, page: &str) -> String {
    let mut citation = Citation::new();
    citation.set_reference_handle(Some(source.to_owned()));
    if !page.is_empty() {
        citation.set_page(page.to_owned());
    }
    citation.handle.clone().unwrap_or_default()
}

mod place_check {
    use super::*;

    struct Fixture {
        phoenix: Place,
        titanic: Place,
        ref_obj: Place,
        amsterdam: PlaceName,
        rotterdam: PlaceName,
        utrecht: PlaceName,
        leiden: PlaceName,
    }

    fn name(value: &str) -> PlaceName {
        let mut name = PlaceName::new();
        name.set_value(value.to_owned());
        name
    }

    fn set_up() -> Fixture {
        let mut phoenix = Place::new();
        phoenix.set_title("Place 1".into());
        let mut titanic = Place::new();
        titanic.set_title("Place 1".into());
        let mut ref_obj = Place::new();
        ref_obj.set_title("Place 1".into());
        Fixture {
            phoenix,
            titanic,
            ref_obj,
            amsterdam: name("Amsterdam"),
            rotterdam: name("Rotterdam"),
            utrecht: name("Utrecht"),
            leiden: name("Leiden"),
        }
    }

    fn city() -> PlaceType {
        PlaceType::from_value(PlaceType::CITY)
    }

    #[test]
    fn test_privacy_merge() {
        let Fixture {
            mut phoenix,
            mut titanic,
            mut ref_obj,
            ..
        } = set_up();
        assert_eq!(phoenix.serialize(), titanic.serialize());
        titanic.set_privacy(true);
        ref_obj.set_privacy(true);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_media_merge() {
        let Fixture {
            mut phoenix,
            mut titanic,
            mut ref_obj,
            ..
        } = set_up();
        let mut mediaref = MediaRef::new();
        mediaref.set_reference_handle(Some("123456".into()));
        titanic.add_media_reference(mediaref.clone());
        ref_obj.add_media_reference(mediaref);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_url_merge() {
        let Fixture {
            mut phoenix,
            mut titanic,
            mut ref_obj,
            ..
        } = set_up();
        let mut url = Url::new();
        url.set_path("http://example.com".into());
        titanic.add_url(url.clone());
        ref_obj.add_url(url);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_note_merge() {
        let Fixture {
            mut phoenix,
            mut titanic,
            mut ref_obj,
            ..
        } = set_up();
        titanic.add_note("123456".into());
        ref_obj.add_note("123456".into());
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_citation_merge() {
        let Fixture {
            mut phoenix,
            mut titanic,
            mut ref_obj,
            ..
        } = set_up();
        let handle = citation_handle("123456", "p.10");
        titanic.add_citation(handle.clone());
        ref_obj.add_citation(handle);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_merge_primary_identical() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.amsterdam.clone());
        f.titanic.set_type(city());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_primary_different() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.rotterdam.clone());
        f.titanic.set_type(city());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_both_different() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.utrecht.clone());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.rotterdam.clone());
        f.titanic.set_type(city());
        f.titanic.add_alternative_name(f.leiden.clone());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        // Base name shouldn't be in alt_names list; alt_names must be in correct order.
        f.ref_obj.add_alternative_name(f.utrecht.clone());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.ref_obj.add_alternative_name(f.leiden.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_alternative_identical() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.rotterdam.clone());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.amsterdam.clone());
        f.titanic.set_type(city());
        f.titanic.add_alternative_name(f.rotterdam.clone());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_alternative_different() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.rotterdam.clone());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.amsterdam.clone());
        f.titanic.set_type(city());
        f.titanic.add_alternative_name(f.utrecht.clone());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.ref_obj.add_alternative_name(f.utrecht.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_prialt_identical() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.rotterdam.clone());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.rotterdam.clone());
        f.titanic.set_type(city());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_prialt2() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.rotterdam.clone());
        f.titanic.set_title("Place 2".into());
        f.titanic.set_name(f.rotterdam.clone());
        f.titanic.set_type(city());
        f.titanic.add_alternative_name(f.amsterdam.clone());
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_merge_empty() {
        let mut f = set_up();
        f.phoenix.set_name(f.amsterdam.clone());
        f.phoenix.set_type(city());
        f.phoenix.add_alternative_name(f.rotterdam.clone());
        f.titanic.set_title("Place 2".into());
        // titanic gets empty name
        f.titanic.set_type(city());
        f.titanic.add_alternative_name(f.utrecht.clone());
        f.titanic.add_alternative_name(PlaceName::new()); // empty alt_name
        f.ref_obj.set_name(f.amsterdam.clone());
        f.ref_obj.set_type(city());
        f.ref_obj.add_alternative_name(f.rotterdam.clone());
        f.ref_obj.add_alternative_name(f.utrecht.clone());
        f.phoenix.merge(&f.titanic);
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }
}

mod repo_check {
    use super::*;

    fn repo() -> Repository {
        let mut repo = Repository::new();
        repo.set_name("Repo 1".into());
        repo.set_type(RepositoryType::from_value(RepositoryType::LIBRARY));
        repo
    }

    #[test]
    fn test_privacy_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = (repo(), repo(), repo());
        assert_eq!(phoenix.serialize(), titanic.serialize());
        titanic.set_privacy(true);
        ref_obj.set_privacy(true);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_note_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = (repo(), repo(), repo());
        titanic.add_note("123456".into());
        ref_obj.add_note("123456".into());
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_url_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = (repo(), repo(), repo());
        let mut url = Url::new();
        url.set_path("http://example.com".into());
        titanic.add_url(url.clone());
        ref_obj.add_url(url);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    /// `RepoCheck.test_replace`. Both citations of the Gramps test are new, so both addresses hold the same handle (`None` there, "" here) and the replacement of "123456" finds nothing: the test checks that the repository is left as it was.
    #[test]
    fn test_replace() {
        let (mut phoenix, _, mut ref_obj) = (repo(), repo(), repo());
        let mut address = Address::new();
        address.set_city("Utrecht".into());
        address.add_citation(citation_handle("123456", ""));
        phoenix.add_address(address);
        let mut address2 = Address::new();
        address2.set_city("Utrecht".into());
        address2.add_citation(citation_handle("654321", ""));
        ref_obj.add_address(address2);
        phoenix.replace_citation_references("123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_address() {
        let (mut phoenix, mut titanic, mut ref_obj) = (repo(), repo(), repo());
        let mut address = Address::new();
        address.set_city("Amsterdam".into());
        titanic.add_address(address.clone());
        ref_obj.add_address(address);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }
}
