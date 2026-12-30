//! Where the files of the media go and under what name (`saga_usecases::media_files`), and "Tidy the files" (`saga_usecases::tidy_media_files`), Saga additions. The people and the images are invented.

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use saga_db::DbGeneric;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit::SaveError;
use saga_usecases::media::{MediaPaths, add_citation_files, add_files, add_person_files};
use saga_usecases::record_image::{self, Kept};
use saga_usecases::tidy_media_files::{self, apply, former_folder, plan, put_aside};

/// An invented couple: Louis Moreau, baptised in 1765, and Anne Albran, married in 1792; each event has a citation.
struct Tree {
    dir: TempDir,
    db: DbGeneric,
    louis: String,
    baptism: String,
    marriage: String,
}

fn event(db: &mut DbGeneric, kind: i32, year: i64) -> (EventRef, String) {
    db.with_txn::<_, saga_db::DbError>("event", |db, trans| {
        let citation = db.add_citation(&mut Citation::new(), trans, true)?;
        let mut event = Event::new();
        event.set_type(EventType::from_value(kind));
        let mut date = event.get_date_object().clone();
        date.set_yr_mon_day(year, 3, 2, None).unwrap();
        event.set_date_object(date);
        event.add_citation(citation.clone());
        let mut event_ref = EventRef::new();
        event_ref.r#ref = Some(db.add_event(&mut event, trans, true)?);
        event_ref.set_role(EventRoleType::from_value(EventRoleType::PRIMARY));
        Ok((event_ref, citation))
    })
    .unwrap()
}

fn person(db: &mut DbGeneric, given: &str, surname: &str, events: Vec<EventRef>) -> String {
    let mut person = Person::new();
    let mut name = Surname::default();
    name.set_surname(surname);
    person.primary_name.first_name = given.to_owned();
    person.primary_name.set_surname_list(vec![name]);
    for event in events {
        person.add_event_ref(event);
    }
    db.with_txn::<_, saga_db::DbError>("person", |db, trans| {
        db.add_person(&mut person, trans, true)
    })
    .unwrap()
}

fn tree(tag: &str) -> Tree {
    let dir = TempDir::new(tag);
    let mut db = DbGeneric::new();
    db.set_mediapath(Some(&dir.file("media").to_string_lossy()));
    let (baptised, baptism) = event(&mut db, EventType::BAPTISM, 1765);
    let louis = person(&mut db, "Louis", "Moreau", vec![baptised]);
    let anne = person(&mut db, "Anne", "Albran", Vec::new());
    let (married, marriage) = event(&mut db, EventType::MARRIAGE, 1792);
    let mut family = Family::new();
    family.father_handle = Some(louis.clone());
    family.mother_handle = Some(anne);
    family.add_event_ref(married);
    db.with_txn::<_, saga_db::DbError>("family", |db, trans| {
        db.add_family(&mut family, trans, true)
    })
    .unwrap();
    Tree {
        dir,
        db,
        louis,
        baptism,
        marriage,
    }
}

impl Tree {
    /// A file of the user, out of the media folder.
    fn file(&self, name: &str) -> PathBuf {
        let file = self.dir.file(name);
        std::fs::write(&file, name).unwrap();
        file
    }

    fn media(&self) -> Vec<Media> {
        let mut all: Vec<Media> = self.db.iter_media().filter_map(Result::ok).collect();
        all.sort_by_key(|m| m.saga_id.clone());
        all
    }

    fn paths(&self) -> Vec<String> {
        self.media().into_iter().map(|m| m.path).collect()
    }

    fn read(&self, path: &str) -> String {
        let full = MediaPaths::of(&self.db).full_path(path).unwrap();
        std::fs::read_to_string(full).unwrap()
    }

    /// A media of the tree as Saga added it before: its file where it is.
    fn add_former(&mut self, path: &str, citation: Option<&str>) -> String {
        let mut media = Media::new();
        media.path = path.to_owned();
        media.mime = "image/jpeg".to_owned();
        media.desc = "A former image".to_owned();
        self.db
            .with_txn::<_, saga_db::DbError>("former", |db, trans| {
                let handle = db.add_media(&mut media, trans, true)?;
                if let Some(citation) = citation {
                    let mut citation = db.get_citation_from_handle(citation)?;
                    let mut media_ref = MediaRef::new();
                    media_ref.r#ref = Some(handle.clone());
                    citation.add_media_reference(media_ref);
                    db.commit_citation(&mut citation, trans, None);
                }
                Ok(handle)
            })
            .unwrap()
    }
}

/// Each file added is copied under the name of who and what it is of, and the user's stays where it was.
#[test]
fn a_file_added_gets_a_name() {
    let mut tree = tree("names");
    // Windows has no file with a colon in its name.
    let five = if cfg!(windows) {
        "five_ a.jpg"
    } else {
        "five: a.jpg"
    };
    let files = ["one.jpg", "two.jpg", "three.JPG", "four.pdf", five];
    let files = files.map(|name| tree.file(name));
    let (baptism, marriage, louis) = (
        tree.baptism.clone(),
        tree.marriage.clone(),
        tree.louis.clone(),
    );
    add_citation_files(&mut tree.db, &baptism, &files[..1]).unwrap();
    add_citation_files(&mut tree.db, &marriage, &files[1..2]).unwrap();
    add_person_files(&mut tree.db, &louis, &files[2..4]).unwrap();
    add_files(&mut tree.db, &files[4..]).unwrap();
    let paths = [
        "Records/MOREAU/MOREAU Louis (I0000) - 1765 baptism - O0000.jpg",
        "Records/MOREAU/MOREAU Louis (I0000) x ALBRAN Anne (I0001) - 1792 marriage - O0001.jpg",
        "Photos/MOREAU/MOREAU Louis (I0000) - photo - O0002.JPG",
        "Other files/MOREAU/MOREAU Louis (I0000) - document - O0003.pdf",
        "Other files/five_ a - O0004.jpg",
    ];
    assert_eq!(tree.paths(), paths);
    for (path, file) in paths.iter().zip(&files) {
        assert_eq!(tree.read(path), std::fs::read_to_string(file).unwrap());
    }
    // The title is still the one of the user's file, and the file is known again.
    assert_eq!(tree.media()[0].desc, "one");
    assert_eq!(add_files(&mut tree.db, &files).unwrap(), None);
    // They are all in their place.
    let plan = plan(&tree.db);
    assert_eq!((plan.names.len(), plan.right, plan.missing), (0, 5, 0));
}

/// A name that is taken by another file is left to it.
#[test]
fn no_file_takes_the_place_of_another() {
    let mut tree = tree("taken");
    let folder = tree.dir.file("media/Other files");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("one - O0000.jpg"), "of the user").unwrap();
    let file = tree.file("one.jpg");
    add_files(&mut tree.db, &[file]).unwrap();
    assert_eq!(tree.paths(), ["Other files/one - O0000 (2).jpg"]);
    assert_eq!(tree.read("Other files/one - O0000.jpg"), "of the user");
    assert_eq!(plan(&tree.db).right, 1);
}

/// When a file cannot be copied, the tree does not change and nothing is left behind.
#[test]
fn a_copy_that_fails_changes_nothing() {
    let mut tree = tree("fails");
    // A file where the folder of the photos should be.
    std::fs::create_dir_all(tree.dir.file("media")).unwrap();
    std::fs::write(tree.dir.file("media/Photos"), "").unwrap();
    let files = [tree.file("four.pdf"), tree.file("one.jpg")];
    let louis = tree.louis.clone();
    let failed = add_person_files(&mut tree.db, &louis, &files);
    assert!(matches!(failed, Err(SaveError::Dialog { .. })));
    assert!(tree.media().is_empty());
    let folder = tree.dir.file("media/Other files/MOREAU");
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 0);
}

/// Names of any length and any letters give a name that the disk takes.
#[test]
fn a_long_name_is_cut() {
    let mut tree = tree("long");
    let long = person(&mut tree.db, &"é".repeat(300), &"ß/..".repeat(100), vec![]);
    let file = tree.file("one.jpg");
    add_person_files(&mut tree.db, &long, &[file]).unwrap();
    let path = tree.paths().remove(0);
    assert_eq!(tree.read(&path), "one.jpg");
    assert_eq!(path.split('/').count(), 3);
    assert!(path.ends_with(" (I0002) - photo - O0000.jpg"), "{path}");
}

/// The image of a view downloaded for a record serves the next one, without its bytes, wherever it is kept.
#[test]
fn a_view_is_downloaded_once() {
    const LINK: &str = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";
    let mut tree = tree("once");
    let (baptism, marriage) = (tree.baptism.clone(), tree.marriage.clone());
    assert!(!record_image::on_disk(&tree.db, LINK, "a.jpg"));
    let bytes = Some(b"a view".as_slice());
    record_image::keep(&mut tree.db, &baptism, LINK, "a.jpg", bytes).unwrap();
    assert_eq!(
        tree.paths(),
        ["Records/MOREAU/MOREAU Louis (I0000) - 1765 baptism - O0000.jpg"]
    );
    assert!(record_image::on_disk(&tree.db, LINK, "a.jpg"));
    let second = record_image::keep(&mut tree.db, &marriage, LINK, "a.jpg", None).unwrap();
    assert!(matches!(second, Kept::Reused(_)));
    assert_eq!(tree.media().len(), 1);
}

/// The tool: the list changes nothing, then the files are copied, those of the user stay, and Undo finds the former ones; those Saga had made are put aside, never deleted.
#[test]
fn the_files_of_a_tree_are_tidied() {
    let mut tree = tree("tidy");
    let archive = "Archives départementales de l'Aisne/view.jpg";
    let base = tree.dir.file("media");
    std::fs::create_dir_all(base.join(archive).parent().unwrap()).unwrap();
    std::fs::write(base.join(archive), "downloaded").unwrap();
    std::fs::write(base.join("mine.jpg"), "mine").unwrap();
    let baptism = tree.baptism.clone();
    let view = tree.add_former(archive, Some(&baptism));
    let mine = tree.add_former("mine.jpg", None);
    tree.add_former("lost.jpg", None);
    tree.add_former("https://photos.example/a.jpg", None);

    let found = plan(&tree.db);
    let names: Vec<_> = found.names.iter().map(|n| (&*n.from, &*n.to)).collect();
    let (record, other) = (
        "Records/MOREAU/MOREAU Louis (I0000) - 1765 baptism - O0000.jpg",
        "Other files/A former image - O0001.jpg",
    );
    assert_eq!(names, [("mine.jpg", other), (archive, record)]);
    assert_eq!((found.right, found.missing, found.former), (0, 1, 0));
    assert!(!base.join("Records").exists());

    let (_, count) = apply(&mut tree.db, &[view.clone(), mine]).unwrap().unwrap();
    assert_eq!(count, 2);
    assert_eq!(tree.paths()[..2], [record, other]);
    assert_eq!(
        (tree.read(record), tree.read(other)),
        ("downloaded".into(), "mine".into())
    );
    assert!(base.join(archive).is_file() && base.join("mine.jpg").is_file());
    // Only the one Saga had downloaded is proposed.
    assert_eq!(plan(&tree.db).former, 1);

    // Undone, the former files are used again: they are not put aside.
    tree.db.undo().unwrap();
    assert_eq!(tree.paths()[..2], [archive, "mine.jpg"]);
    assert_eq!(put_aside(&mut tree.db).unwrap(), 0);
    assert!(base.join(archive).is_file());
    tree.db.redo().unwrap();

    assert_eq!(put_aside(&mut tree.db).unwrap(), 1);
    let aside = former_folder(&tree.db).unwrap();
    assert_eq!(
        std::fs::read_to_string(aside.join(archive)).unwrap(),
        "downloaded"
    );
    assert!(!base.join(archive).parent().unwrap().exists());
    assert!(base.join("mine.jpg").is_file());
    assert_eq!(tree.read(record), "downloaded");
    assert_eq!(plan(&tree.db).former, 0);
    assert_eq!(apply(&mut tree.db, &[view]).unwrap(), None);
}

/// After a name is corrected, the tool gives the file its new name, and proposes the former one.
#[test]
fn a_corrected_name_is_followed() {
    let mut tree = tree("corrected");
    let (file, baptism) = (tree.file("one.jpg"), tree.baptism.clone());
    add_citation_files(&mut tree.db, &baptism, &[file]).unwrap();
    let mut louis = tree.db.get_person_from_handle(&tree.louis).unwrap();
    louis.primary_name.first_name = "Jean Louis".to_owned();
    saga_usecases::edit::save_person(&mut tree.db, &mut louis).unwrap();
    let former = "Records/MOREAU/MOREAU Louis (I0000) - 1765 baptism - O0000.jpg";
    assert_eq!(tree.paths(), [former]);
    let media: Vec<_> = plan(&tree.db).names.into_iter().map(|n| n.media).collect();
    apply(&mut tree.db, &media).unwrap();
    assert_eq!(
        tree.paths(),
        ["Records/MOREAU/MOREAU Jean Louis (I0000) - 1765 baptism - O0000.jpg"]
    );
    assert_eq!(tidy_media_files::put_aside(&mut tree.db).unwrap(), 1);
    assert!(former_folder(&tree.db).unwrap().join(former).is_file());
    assert!(Path::new(&tree.dir.file("one.jpg")).is_file());
}
