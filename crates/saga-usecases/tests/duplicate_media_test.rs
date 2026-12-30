//! "Duplicate media" (`saga_usecases::duplicate_media`, a Saga addition), on Gramps' example: which media are the same, and what each record keeps once they are one.

mod common;

use common::{TempDir, example_db};
use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_usecases::duplicate_media::{different, merge, pair_of, same, set_different};
use saga_usecases::tidy_media_files;
use saga_usecases::transcription::{Holder, keep, of_citation, records_on, transcript};

/// The example without its media, its media folder in the test's.
fn tree(dir: &TempDir) -> DbGeneric {
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    db
}

fn add_media(db: &mut DbGeneric, id: &str, path: &str, title: &str) -> String {
    let mut media = Media::new();
    media.saga_id = Some(id.to_owned());
    media.path = path.to_owned();
    media.mime = "image/jpeg".to_owned();
    media.desc = title.to_owned();
    db.with_txn::<_, DbError>("media", |db, trans| db.add_media(&mut media, trans, true))
        .unwrap()
}

fn shown(media: &str, rect: Option<[i32; 4]>) -> MediaRef {
    let mut one = MediaRef::new();
    one.r#ref = Some(media.to_owned());
    one.rect = rect;
    one
}

/// A record: a citation of the first source, with this image.
fn add_record(db: &mut DbGeneric, page: &str, image: MediaRef) -> String {
    let mut citation = Citation::new();
    citation.page = page.to_owned();
    citation.source_handle = db.get_source_handles().first().cloned();
    citation.media_list.push(image);
    db.with_txn::<_, DbError>("record", |db, trans| {
        db.add_citation(&mut citation, trans, true)
    })
    .unwrap()
}

fn images_of(list: &[MediaRef]) -> Vec<(String, Option<[i32; 4]>)> {
    list.iter()
        .map(|r| (r.r#ref.clone().unwrap(), r.rect))
        .collect()
}

/// The groups of the media added by the test.
fn groups(db: &DbGeneric) -> Vec<Vec<String>> {
    let id = |h: &String| db.get_media_from_handle(h).unwrap().saga_id.unwrap();
    let groups = same(db).into_iter();
    groups
        .map(|g| g.iter().map(id).collect::<Vec<_>>())
        .filter(|g| g[0].starts_with('T'))
        .collect()
}

#[test]
fn the_same_content_is_found_under_any_name() {
    let dir = TempDir::new("same-media");
    let mut db = tree(&dir);
    for (name, bytes) in [
        ("one.jpg", "a view"),
        ("two.jpg", "a view"),
        ("other.jpg", "b view"),
        ("longer.jpg", "a longer view"),
        ("empty.jpg", ""),
        ("void.jpg", ""),
    ] {
        std::fs::write(dir.file(name), bytes).unwrap();
        // No checksum, as after some imports.
        add_media(&mut db, &format!("T{name}"), name, name);
    }
    for (id, path) in [
        ("Tu1", "https://example.org/1.jpg"),
        ("Tu2", "https://example.org/1.jpg"),
        ("Tu3", "https://example.org/3.jpg"),
    ] {
        add_media(&mut db, id, path, "On the web");
    }
    assert_eq!(
        groups(&db),
        [vec!["Tone.jpg", "Ttwo.jpg"], vec!["Tu1", "Tu2"]]
    );
    // The file is read: a checksum that says otherwise, since the image was cropped, is not believed.
    std::fs::write(dir.file("two.jpg"), "c view").unwrap();
    let two = db.get_media_from_saga_id("Ttwo.jpg").unwrap().unwrap();
    let mut two = two;
    two.checksum = saga_db::file::md5_hex(b"a view");
    db.with_txn::<_, DbError>("sum", |db, trans| {
        db.commit_media(&mut two, trans, None);
        Ok(())
    })
    .unwrap();
    assert_eq!(groups(&db), [vec!["Tu1", "Tu2"]]);
    // A file that is not here counts by its checksum.
    let gone = add_media(&mut db, "Tgone", "gone.jpg", "Gone");
    let mut gone = db.get_media_from_handle(&gone).unwrap();
    gone.checksum = saga_db::file::md5_hex(b"a longer view");
    let mut longer = db.get_media_from_saga_id("Tlonger.jpg").unwrap().unwrap();
    longer.checksum = gone.checksum.clone();
    db.with_txn::<_, DbError>("sum", |db, trans| {
        db.commit_media(&mut gone, trans, None);
        db.commit_media(&mut longer, trans, None);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        groups(&db),
        [vec!["Tgone", "Tlonger.jpg"], vec!["Tu1", "Tu2"]]
    );
}

/// One view with the birth of someone and the marriage of someone else: the image is one, the records stay two, each with its page, its frame and its transcription, even those kept with the images.
#[test]
fn two_records_of_one_view_stay_two() {
    let dir = TempDir::new("two-records");
    let mut db = tree(&dir);
    let one = add_media(&mut db, "T1", "one.jpg", "");
    let two = add_media(&mut db, "T2", "two.jpg", "Vervins, page 3");
    let (left, right) = ([2, 34, 49, 63], [51, 4, 98, 33]);
    let birth = add_record(&mut db, "page 3, record no. 6", shown(&one, Some(left)));
    let marriage = add_record(&mut db, "page 3, record no. 8", shown(&two, Some(right)));
    keep(&mut db, &Holder::Media(one.clone()), "Born this day").unwrap();
    keep(&mut db, &Holder::Media(two.clone()), "Married this day").unwrap();
    let media = db.get_number_of_media();

    let lists = [vec![one.clone(), two.clone()]];
    let (_, count) = merge(&mut db, &lists).unwrap().unwrap();
    assert_eq!(count, 1);
    assert_eq!(db.get_number_of_media(), media - 1);
    assert!(!db.has_media_handle(&two));
    assert_eq!(records_on(&db, &one), [birth.clone(), marriage.clone()]);
    for (record, page, frame, text) in [
        (&birth, "page 3, record no. 6", left, "Born this day"),
        (&marriage, "page 3, record no. 8", right, "Married this day"),
    ] {
        let citation = db.get_citation_from_handle(record).unwrap();
        assert_eq!(citation.page, page);
        assert_eq!(
            images_of(&citation.media_list),
            [(one.clone(), Some(frame))]
        );
        assert_eq!(of_citation(&db, record).unwrap().get(), text);
    }
    assert!(transcript(&db, &one).is_none());
    // The title the one kept did not have.
    let kept = db.get_media_from_handle(&one).unwrap();
    assert_eq!(kept.desc, "Vervins, page 3");

    // One undo step takes it all back.
    db.undo().unwrap();
    assert_eq!(db.get_number_of_media(), media);
    let citation = db.get_citation_from_handle(&marriage).unwrap();
    assert_eq!(
        images_of(&citation.media_list),
        [(two.clone(), Some(right))]
    );
    assert_eq!(transcript(&db, &two).unwrap().get(), "Married this day");
    assert_eq!(merge(&mut db, &[vec![one]]).unwrap(), None);
}

/// Someone who had the image three times has it once for each frame: two frames are two records.
#[test]
fn a_person_keeps_each_frame_once() {
    let dir = TempDir::new("frames");
    let mut db = tree(&dir);
    let media: Vec<String> = (1..=4)
        .map(|i| add_media(&mut db, &format!("T{i}"), &format!("{i}.jpg"), "A view"))
        .collect();
    let (birth, margin) = ([3, 53, 99, 98], [0, 53, 20, 98]);
    let person = db.iter_people().filter_map(Result::ok).next().unwrap();
    let mut person = person;
    person.media_list = vec![
        shown(&media[1], None),
        shown(&media[0], Some(birth)),
        shown(&media[2], Some(margin)),
        shown(&media[3], Some(birth)),
    ];
    db.with_txn::<_, DbError>("images", |db, trans| {
        db.commit_person(&mut person, trans, None);
        Ok(())
    })
    .unwrap();
    // Two lists that meet: the last goes where the second went.
    let lists = [
        media[..3].to_vec(),
        vec![media[1].clone(), media[3].clone()],
    ];
    let (_, count) = merge(&mut db, &lists).unwrap().unwrap();
    assert_eq!(count, 3);
    let person = db
        .get_person_from_handle(person.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        images_of(person.get_media_list()),
        [
            (media[0].clone(), Some(birth)),
            (media[0].clone(), Some(margin))
        ]
    );
}

#[test]
fn a_note_both_have_stays_once() {
    let dir = TempDir::new("notes");
    let mut db = tree(&dir);
    let one = add_media(&mut db, "T1", "one.jpg", "A view");
    let two = add_media(&mut db, "T2", "two.jpg", "A view");
    let notes = db.get_number_of_notes();
    for (media, texts) in [(&one, vec!["Attic"]), (&two, vec!["Attic", "Torn"])] {
        let mut owner = db.get_media_from_handle(media).unwrap();
        db.with_txn::<_, DbError>("notes", |db, trans| {
            for text in texts {
                let note = db.add_note(&mut Note::new(text), trans, true)?;
                owner.add_note(note);
            }
            db.commit_media(&mut owner, trans, None);
            Ok(())
        })
        .unwrap();
    }
    merge(&mut db, &[vec![one.clone(), two]]).unwrap();
    let kept = db.get_media_from_handle(&one).unwrap();
    let texts: Vec<String> = kept
        .note_list
        .iter()
        .map(|n| db.get_note_from_handle(n).unwrap().get())
        .collect();
    assert_eq!(texts, ["Attic", "Torn"]);
    assert_eq!(db.get_number_of_notes(), notes + 2);
}

/// The files stay; the one Saga had written can be put aside with "Tidy the files", and no longer once Undo gave it back to its media.
#[test]
fn the_files_stay() {
    let dir = TempDir::new("files-stay");
    let mut db = tree(&dir);
    std::fs::create_dir_all(dir.file("Photos/MARTIN")).unwrap();
    let names = ["mine.jpg", "Photos/MARTIN/MARTIN Jean - T2.jpg"];
    for name in names {
        std::fs::write(dir.file(name), "a view").unwrap();
    }
    let one = add_media(&mut db, "T1", names[0], "A view");
    let two = add_media(&mut db, "T2", names[1], "A view");
    let former = tidy_media_files::plan(&db).former;
    merge(&mut db, &[vec![one, two]]).unwrap();
    assert!(names.iter().all(|name| dir.file(name).is_file()));
    assert_eq!(tidy_media_files::plan(&db).former, former + 1);
    db.undo().unwrap();
    assert_eq!(tidy_media_files::plan(&db).former, former);
}

#[test]
fn images_said_different_are_remembered() {
    let dir = TempDir::new("different");
    let mut db = tree(&dir);
    let all = ["c", "a", "b"].map(str::to_owned);
    set_different(&mut db, &all[..2]);
    set_different(&mut db, &all);
    let pairs = different(&db);
    assert_eq!(pairs.len(), 3);
    assert!(pairs.contains(&pair_of("c", "a")) && pairs.contains(&pair_of("b", "c")));
}
