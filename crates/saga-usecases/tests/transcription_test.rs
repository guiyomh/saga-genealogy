//! The transcription of a record's image (`saga_usecases::transcription`, a Saga addition), on Gramps' example tree and on a small one made here.

mod common;

use common::example_db;
use saga_db::generic::DbGeneric;
use saga_model::SagaType;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_usecases::transcription::{Known, keep, keep_all, known, known_of_citation, transcript};

/// A media object of the example without notes.
fn bare_media(db: &DbGeneric) -> String {
    db.iter_media()
        .filter_map(Result::ok)
        .find(|m| m.get_note_list().is_empty())
        .and_then(|m| m.handle)
        .expect("a media object")
}

#[test]
fn a_transcription_is_kept_then_corrected_in_the_same_note() {
    let mut db = example_db();
    let media = bare_media(&db);
    let notes = db.get_number_of_notes();
    assert!(transcript(&db, &media).is_none());
    assert!(
        keep(&mut db, &media, " L'an mil huit cent \n")
            .unwrap()
            .is_some()
    );
    let note = transcript(&db, &media).expect("the note");
    assert_eq!(note.get(), "L'an mil huit cent");
    assert_eq!(note.get_type().value(), NoteType::TRANSCRIPT);
    assert_eq!(db.get_number_of_notes(), notes + 1);

    assert!(
        keep(&mut db, &media, "L'an mil huit cent dix")
            .unwrap()
            .is_some()
    );
    assert_eq!(transcript(&db, &media).unwrap().handle, note.handle);
    assert_eq!(
        transcript(&db, &media).unwrap().get(),
        "L'an mil huit cent dix"
    );
    assert_eq!(db.get_number_of_notes(), notes + 1);
    assert_eq!(
        keep(&mut db, &media, "L'an mil huit cent dix").unwrap(),
        None
    );
    assert!(keep(&mut db, &media, " \n").is_err());

    // Each is undone at once, the note and its link together.
    db.undo().unwrap();
    assert_eq!(transcript(&db, &media).unwrap().get(), "L'an mil huit cent");
    db.undo().unwrap();
    assert!(transcript(&db, &media).is_none());
    assert_eq!(db.get_number_of_notes(), notes);
}

/// A note of another type is the user's own: it stays, and is not the transcription.
#[test]
fn another_note_is_not_a_transcription() {
    let mut db = example_db();
    let media = bare_media(&db);
    let mut owner = db.get_media_from_handle(&media).unwrap();
    let mut remark = Note::new("Found in the attic");
    db.with_txn::<_, saga_db::DbError>("notes", |db, trans| {
        db.add_note(&mut remark, trans, true)?;
        owner.add_note(remark.handle.clone().unwrap());
        db.commit_media(&mut owner, trans, None);
        Ok(())
    })
    .unwrap();
    assert!(transcript(&db, &media).is_none());
    keep(&mut db, &media, "L'an mil").unwrap();
    assert_eq!(transcript(&db, &media).unwrap().get(), "L'an mil");
    let first = db.get_media_from_handle(&media).unwrap().get_note_list()[0].clone();
    assert_eq!(
        db.get_note_from_handle(&first).unwrap().get(),
        "Found in the attic"
    );
}

/// What the tree knows comes through the citation that has the image: the event, its place and year, the person and the parents.
#[test]
fn what_the_tree_knows_of_a_record() {
    let mut db = example_db();
    // An image nothing uses yet.
    let mut image = Media::new();
    image.path = "record.jpg".to_owned();
    db.with_txn::<_, saga_db::DbError>("media", |db, trans| {
        db.add_media(&mut image, trans, true)?;
        Ok(())
    })
    .unwrap();
    let media = image.handle.expect("a handle");
    let (mut birth, person) = db
        .iter_people()
        .filter_map(Result::ok)
        .find_map(|p| {
            let family = p.get_main_parents_family_handle()?;
            let family = db.get_family_from_handle(family).ok()?;
            family.father_handle.as_ref()?;
            family.mother_handle.as_ref()?;
            let birth = p.get_birth_ref()?.r#ref.clone()?;
            let birth = db.get_event_from_handle(&birth).ok()?;
            (birth.date().get_year() > 0 && !birth.place.is_empty()).then(|| (birth, p.clone()))
        })
        .expect("a birth");
    // The record of the birth, with its image.
    let mut citation = Citation::new();
    citation.source_handle = db
        .iter_sources()
        .filter_map(Result::ok)
        .find_map(|s| s.handle);
    let mut media_ref = MediaRef::new();
    media_ref.r#ref = Some(media.clone());
    citation.add_media_reference(media_ref);
    assert_eq!(known(&db, &media), Known::default());
    db.with_txn::<_, saga_db::DbError>("citation", |db, trans| {
        db.add_citation(&mut citation, trans, true)?;
        birth
            .citation_list
            .push(citation.handle.clone().expect("a handle"));
        db.commit_event(&mut birth, trans, None);
        Ok(())
    })
    .unwrap();
    assert_eq!(
        known_of_citation(&db, citation.handle.as_deref().unwrap()),
        known(&db, &media)
    );
    let Known { record, people } = known(&db, &media);
    assert!(record.starts_with("Birth, "), "{record}");
    let year = birth.date().get_year().to_string();
    assert!(record.ends_with(&year), "{record}");
    assert_eq!(record.matches(&year).count(), 1, "{record}");
    let given = &person.primary_name.first_name;
    assert!(people.contains(&format!("{given} ")), "{people}");
    assert!(people.contains(", child of "), "{people}");
    assert!(people.contains(" and "), "{people}");
}

/// A record over two images: each keeps its text in its own note, in one transaction; an image without a text keeps the note it has.
#[test]
fn the_text_of_each_image_goes_in_its_own_note() {
    let mut db = example_db();
    let first = bare_media(&db);
    let second = db
        .iter_media()
        .filter_map(Result::ok)
        .find(|m| m.get_note_list().is_empty() && m.handle.as_deref() != Some(&first))
        .and_then(|m| m.handle)
        .expect("a second media object");
    let notes = db.get_number_of_notes();
    let undos = db.get_undodb().undo_count();
    let texts = |a: &str, b: &str| {
        [
            (first.clone(), a.to_owned()),
            (second.clone(), b.to_owned()),
        ]
    };
    keep_all(&mut db, &texts("L'an mil", "a comparu")).unwrap();
    assert_eq!(transcript(&db, &first).unwrap().get(), "L'an mil");
    assert_eq!(transcript(&db, &second).unwrap().get(), "a comparu");
    assert_eq!(db.get_number_of_notes(), notes + 2);
    assert_eq!(db.get_undodb().undo_count(), undos + 1);

    keep_all(&mut db, &texts("L'an mil huit cent", " ")).unwrap();
    assert_eq!(transcript(&db, &first).unwrap().get(), "L'an mil huit cent");
    assert_eq!(transcript(&db, &second).unwrap().get(), "a comparu");
    assert_eq!(db.get_number_of_notes(), notes + 2);
    assert!(keep_all(&mut db, &texts("", " ")).is_err());

    db.undo().unwrap();
    db.undo().unwrap();
    assert!(transcript(&db, &first).is_none() && transcript(&db, &second).is_none());
}
