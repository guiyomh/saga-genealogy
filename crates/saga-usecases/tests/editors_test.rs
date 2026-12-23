//! The save rules of the editors D17 to D22 (`saga_usecases::edit`) on Gramps' example, each in one transaction that `DbGeneric::undo` takes back. The editors themselves are tested in `crates/saga-app/tests/editors_test.rs`.

mod common;

use common::{TempDir, example_db};
use saga_db::dbconst::ObjKey;
use saga_db::file::FileEnv;
use saga_db::generic::DbGeneric;
use saga_model::address::Address;
use saga_model::childreftype::ChildRefType;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::url::Url;
use saga_model::urltype::UrlType;
use saga_usecases::edit::{self, SaveError};
use saga_usecases::media::MediaPaths;

fn date(text: &str) -> saga_date::date::Date {
    let mut date = saga_date::date::Date::default();
    saga_date::datehandler::set_date(&mut date, text);
    date
}

fn dialog_title(result: Result<Option<String>, SaveError>) -> String {
    match result {
        Err(SaveError::Dialog { title, .. }) => title,
        other => panic!("expected a dialog, got {other:?}"),
    }
}

/// Save, check the transaction is one and named `message`, undo it.
fn once(db: &mut DbGeneric, message: &str, save: impl FnOnce(&mut DbGeneric) -> edit::Saved) {
    let before = db.get_undodb().undo_count();
    assert_eq!(save(db).expect("saved").as_deref(), Some(message));
    assert_eq!(db.get_undodb().undo_count(), before + 1);
    assert_eq!(
        edit::undo_label(db).as_deref(),
        Some(format!("Undo {message}").as_str())
    );
}

/// D18: a new place with another name in another language, enclosed by a place of the tree from a date, and coordinates pasted; Undo takes it back.
#[test]
fn place_with_names_enclosure_and_coordinates() {
    let mut db = example_db();
    let enclosing = db.iter_places().next().unwrap().unwrap();
    let mut place = Place::new();
    let mut name = PlaceName::new();
    name.set_value("Synthville".into());
    name.set_language("fr".into());
    place.set_name(name);
    let mut other = PlaceName::new();
    other.set_value("Synthstadt".into());
    other.set_language("de".into());
    other.set_date_object(date("before 1850"));
    place.alt_names.push(other);
    let mut up = PlaceRef::new();
    up.r#ref = enclosing.handle.clone();
    up.set_date_object(date("from 1790"));
    place.placeref_list.push(up);
    // `set_latlongitude` of a pasted "latitude, longitude".
    let (lat, lon) = edit::split_latlon("48,6412, -3,4518").unwrap();
    assert_eq!((lat.as_str(), lon.as_str()), ("48.6412", "-3.4518"));
    assert_eq!(
        edit::split_latlon("1.5,2.5"),
        Some(("1.5".into(), "2.5".into()))
    );
    assert_eq!(edit::split_latlon("48.6412"), None);
    assert_eq!(edit::latitude_error(&lat), None);
    assert_eq!(edit::longitude_error(&lon), None);
    assert_eq!(edit::latitude_error(""), None);
    assert!(
        edit::latitude_error("north")
            .unwrap()
            .starts_with("Invalid latitude")
    );
    assert!(
        edit::longitude_error("200x")
            .unwrap()
            .starts_with("Invalid longitude")
    );
    place.set_latitude(lat);
    place.set_longitude(lon);
    let title = saga_calc::display_place::displayer()
        .display(&db, Some(&place), None, 0)
        .unwrap();
    let parent = saga_calc::display_place::displayer()
        .display(&db, Some(&enclosing), None, 0)
        .unwrap();
    assert_eq!(title, format!("Synthville, {parent}"));
    let places = db.get_number_of(ObjKey::Place);
    once(&mut db, &format!("Add Place ({title})"), |db| {
        edit::save_place(db, &mut place)
    });
    let saved = db
        .get_place_from_handle(place.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.alt_names[0].get_value(), "Synthstadt");
    assert_eq!(saved.placeref_list[0].r#ref, enclosing.handle);
    assert_eq!(saved.get_latitude(), "48.6412");
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of(ObjKey::Place), places);
}

/// D19: a source given two repositories, with call number and media type, saved in one transaction.
#[test]
fn source_with_repositories() {
    let mut db = example_db();
    let mut source = db.iter_sources().next().unwrap().unwrap();
    let before = source.reporef_list.clone();
    let repos: Vec<Repository> = db
        .iter_repositories()
        .filter_map(Result::ok)
        .take(2)
        .collect();
    for (i, repo) in repos.iter().enumerate() {
        let mut r = RepoRef::new();
        r.r#ref = repo.handle.clone();
        r.set_call_number(format!("6 M 41{i}"));
        r.set_media_type(SourceMediaType::from_value(SourceMediaType::BOOK));
        source.reporef_list.push(r);
    }
    let title = source.get_title().clone();
    once(&mut db, &format!("Edit Source ({title})"), |db| {
        edit::save_source(db, &mut source)
    });
    let saved = db
        .get_source_from_handle(source.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.reporef_list.len(), before.len() + 2);
    assert_eq!(
        saved.reporef_list.last().unwrap().get_call_number(),
        "6 M 411"
    );
    assert!(db.undo().unwrap());
    let undone = db
        .get_source_from_handle(source.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(undone.reporef_list, before);
}

/// D20: a new repository with an address and an internet link.
#[test]
fn repository_with_address_and_link() {
    let mut db = example_db();
    let mut repo = Repository::new();
    repo.set_name("Synthetic archives".into());
    let mut address = Address::new();
    address.street = "4 Register Lane".into();
    address.city = "Port Synth".into();
    address.postal = "29990".into();
    repo.address_list.push(address);
    let mut url = Url::new();
    url.set_type(UrlType::from_value(UrlType::WEB_HOME));
    url.set_path("https://archives.example".into());
    url.set_description("Home".into());
    repo.urls.push(url);
    once(&mut db, "Add Repository (Synthetic archives)", |db| {
        edit::save_repository(db, &mut repo)
    });
    let saved = db
        .get_repository_from_handle(repo.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.address_list[0].city, "Port Synth");
    assert_eq!(saved.urls[0].get_path(), "https://archives.example");
    assert!(db.undo().unwrap());
    assert!(
        db.get_repository_from_handle(repo.handle.as_ref().unwrap())
            .is_err()
    );
}

/// D21: a media whose file is under the base media path gets a relative path and its MIME type; a missing file is refused as `EditMedia.save` refuses it.
#[test]
fn media_with_relative_path() {
    let dir = TempDir::new("editors-media");
    std::fs::create_dir_all(dir.file("scans")).unwrap();
    let file = dir.file("scans/register-012.png");
    std::fs::write(&file, b"not really a picture").unwrap();
    let paths = MediaPaths {
        mediapath: Some(dir.0.to_string_lossy().into_owned()),
        save_path: None,
        env: FileEnv::from_process(),
    };
    let relative = edit::media_file_path(&paths, &file.to_string_lossy());
    assert_eq!(relative, "scans/register-012.png");

    let mut db = example_db();
    let mut media = Media::new();
    media.set_description("Synthetic register, f. 12".into());
    assert_eq!(
        dialog_title(edit::save_media(
            &mut db,
            &mut media.clone(),
            "scans/missing.png",
            &paths
        )),
        "There is no media matching the current path value!"
    );
    assert_eq!(
        dialog_title(edit::save_media(&mut db, &mut Media::new(), "", &paths)),
        "Cannot save media object"
    );
    once(
        &mut db,
        "Add Media Object (Synthetic register, f. 12)",
        |db| edit::save_media(db, &mut media, &relative, &paths),
    );
    assert_eq!(media.get_mime_type(), "image/png");
    assert_eq!(media.get_path(), "scans/register-012.png");
    assert!(db.undo().unwrap());
    assert!(
        db.get_media_from_handle(media.handle.as_ref().unwrap())
            .is_err()
    );
}

/// D17: a child's relationship to the father changed, saved as "Edit Family"; the children sorted by birth.
#[test]
fn family_child_relation() {
    let mut db = example_db();
    let mut family = db
        .iter_families()
        .filter_map(Result::ok)
        .find(|f| f.get_child_ref_list().len() >= 3)
        .unwrap();
    let before = family.get_child_ref_list()[0].clone();
    let mut refs = family.get_child_ref_list().clone();
    refs[0].set_father_relation(ChildRefType::from_value(ChildRefType::ADOPTED));
    family.set_child_ref_list(refs);
    once(&mut db, "Edit Family", |db| {
        edit::save_family(db, &mut family)
    });
    let saved = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        saved.get_child_ref_list()[0].get_father_relation().value(),
        ChildRefType::ADOPTED
    );
    assert!(db.undo().unwrap());
    let undone = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(undone.get_child_ref_list()[0], before);

    // Sort by birth: the keys of `column_birth_sort` in order, and a stable sort.
    let sorted = edit::children_by_birth(&db, undone.get_child_ref_list());
    assert_eq!(sorted.len(), undone.get_child_ref_list().len());
    let keys: Vec<i64> = sorted
        .iter()
        .map(|r| {
            let p = db
                .get_person_from_handle(r.r#ref.as_ref().unwrap())
                .unwrap();
            edit::birth_sort_value(&db, &p)
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
}

/// Tags: one created as `EditTag` creates it, then set on a note; each its own transaction.
#[test]
fn tags_created_and_set() {
    let mut db = example_db();
    let tags = db.get_number_of_tags();
    assert_eq!(
        dialog_title({
            let mut blank = edit::new_tag(&db, "  ");
            edit::save_new_tag(&mut db, &mut blank)
        }),
        "Cannot save tag"
    );
    let mut tag = edit::new_tag(&db, "To check");
    assert_eq!(tag.get_priority(), tags as i64);
    once(&mut db, "Add Tag (To check)", |db| {
        edit::save_new_tag(db, &mut tag)
    });
    let handle = tag.handle.clone().unwrap();
    let mut note = db.iter_notes().next().unwrap().unwrap();
    note.tag_list.push(handle.clone());
    once(&mut db, "Edit Note", |db| edit::save_note(db, &mut note));
    assert!(
        db.get_note_from_handle(note.handle.as_ref().unwrap())
            .unwrap()
            .tag_list
            .contains(&handle)
    );
    assert!(db.undo().unwrap());
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of_tags(), tags);
}
