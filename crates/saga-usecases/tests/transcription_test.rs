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
use saga_usecases::tidy_transcriptions::{Case, Move, apply, plan};
use saga_usecases::transcription::{
    Holder, Known, correct, holder_of, is_missing, keep, keep_read, known, known_of_citation,
    of_citation, records_on, text, transcript,
};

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
    let holder = Holder::Media(media.clone());
    let notes = db.get_number_of_notes();
    assert!(transcript(&db, &media).is_none());
    assert!(
        keep(&mut db, &holder, " L'an mil huit cent \n")
            .unwrap()
            .is_some()
    );
    let note = transcript(&db, &media).expect("the note");
    assert_eq!(note.get(), "L'an mil huit cent");
    assert_eq!(note.get_type().value(), NoteType::TRANSCRIPT);
    assert_eq!(db.get_number_of_notes(), notes + 1);

    assert!(
        keep(&mut db, &holder, "L'an mil huit cent dix")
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
        keep(&mut db, &holder, "L'an mil huit cent dix").unwrap(),
        None
    );
    assert!(keep(&mut db, &holder, " \n").is_err());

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
    keep(&mut db, &Holder::Media(media.clone()), "L'an mil").unwrap();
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

/// Citations of one source with these images, in one transaction.
fn records(db: &mut DbGeneric, images: &[(&str, &[&str])]) -> Vec<String> {
    let source = db.iter_sources().find_map(|s| s.ok()?.handle);
    let mut added = Vec::new();
    for (page, media) in images {
        let mut citation = Citation::new();
        citation.source_handle = source.clone();
        citation.page = (*page).to_owned();
        for media in *media {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some((*media).to_owned());
            citation.add_media_reference(media_ref);
        }
        db.with_txn("citation", |db, trans| {
            db.add_citation(&mut citation, trans, true)
        })
        .unwrap();
        added.push(citation.handle.unwrap());
    }
    added
}

fn images(db: &DbGeneric, count: usize) -> Vec<String> {
    let bare = db.iter_media().filter_map(Result::ok).filter(|m| {
        let handle = m.handle.as_deref().unwrap();
        m.get_note_list().is_empty() && records_on(db, handle).is_empty()
    });
    let found: Vec<String> = bare.filter_map(|m| m.handle).take(count).collect();
    assert_eq!(found.len(), count);
    found
}

fn on(citation: &str) -> Holder {
    Holder::Citation(citation.to_owned())
}

/// Two records on one image have each their text; the image alone does not say which one is meant.
#[test]
fn each_record_of_an_image_has_its_text() {
    let mut db = example_db();
    let media = images(&db, 1).remove(0);
    assert_eq!(holder_of(&db, &media), Some(Holder::Media(media.clone())));
    let first = records(&mut db, &[("page 3, record no. 10", &[&media])]).remove(0);
    assert_eq!(holder_of(&db, &media), Some(on(&first)));
    let second = records(&mut db, &[("page 3, record no. 9", &[&media])]).remove(0);
    assert_eq!(holder_of(&db, &media), None);
    // In the order of their numbers.
    assert_eq!(records_on(&db, &media), [second.clone(), first.clone()]);

    keep(&mut db, &on(&first), "Le dix").unwrap();
    assert!(is_missing(&db, &media));
    keep(&mut db, &on(&second), "Le neuf").unwrap();
    assert!(!is_missing(&db, &media));
    assert_eq!(of_citation(&db, &first).unwrap().get(), "Le dix");
    assert_eq!(of_citation(&db, &second).unwrap().get(), "Le neuf");
    assert!(transcript(&db, &media).is_none());
}

/// A record over two images has one text, that of the images in their order. Reading one of them again adds what is new, and never takes the place of the whole.
#[test]
fn a_record_over_two_images_has_one_text() {
    let mut db = example_db();
    let media = images(&db, 2);
    let record = records(&mut db, &[("views 1-2", &[&media[0], &media[1]])]).remove(0);
    let texts = |a: &str, b: &str| [a.to_owned(), b.to_owned()];
    let text = |db: &DbGeneric| of_citation(db, &record).unwrap().get();
    keep_read(&mut db, &record, &texts("L'an mil", "a comparu")).unwrap();
    assert_eq!(text(&db), "L'an mil\n\na comparu");
    assert_eq!(
        keep_read(&mut db, &record, &texts("L'an mil", "")).unwrap(),
        None
    );
    keep_read(&mut db, &record, &texts("", "a déclaré")).unwrap();
    assert_eq!(text(&db), "L'an mil\n\na comparu\n\na déclaré");
    keep_read(&mut db, &record, &texts("L'an deux", "a signé")).unwrap();
    assert_eq!(text(&db), "L'an deux\n\na signé");
    assert!(keep_read(&mut db, &record, &texts("", " ")).is_err());
}

fn on_image(db: &mut DbGeneric, media: &str, text: &str) {
    keep(db, &Holder::Media(media.to_owned()), text).unwrap();
}

/// The transcriptions of the images go to their records: at once for one record, together for a record over several images, where the user says for an image with several records, after the text a record has; an image without a record keeps its own. One Undo brings all back.
#[test]
fn the_transcriptions_of_the_images_go_to_their_records() {
    let mut db = example_db();
    let media = images(&db, 6);
    let staying = plan(&db).staying;
    assert!(plan(&db).found.is_empty());
    for (i, media) in media.iter().enumerate() {
        on_image(&mut db, media, &format!("texte {i}"));
    }
    let acts = records(
        &mut db,
        &[
            ("one", &[&media[0]]),
            ("two views", &[&media[2], &media[1]]),
            ("record no. 7", &[&media[3]]),
            ("record no. 8", &[&media[3]]),
            ("has one", &[&media[4]]),
        ],
    );
    keep(&mut db, &on(&acts[4]), "mon texte").unwrap();
    let note = transcript(&db, &media[0]).unwrap().handle;

    let found = plan(&db);
    assert_eq!(found.staying, staying + 1);
    let cases: Vec<Case> = found.found.iter().map(|f| f.case).collect();
    assert_eq!(
        cases,
        [
            Case::SeveralRecords,
            Case::Both,
            Case::SeveralImages,
            Case::One
        ]
    );
    assert_eq!(
        found.found[0].records,
        [(acts[2].clone(), None), (acts[3].clone(), None)]
    );
    assert_eq!(
        found.found[1].records,
        [(acts[4].clone(), Some("mon texte".to_owned()))]
    );
    // In the order of the views, not of the media.
    let order: Vec<&str> = found.found[2]
        .texts
        .iter()
        .map(|t| t.text.as_str())
        .collect();
    assert_eq!(order, ["texte 2", "texte 1"]);

    let to = |media: &[&String], citation: &String| Move {
        media: media.iter().map(|m| (*m).clone()).collect(),
        citation: citation.clone(),
    };
    let moves = [
        to(&[&media[0]], &acts[0]),
        to(&[&media[1], &media[2]], &acts[1]),
        to(&[&media[3]], &acts[3]),
        to(&[&media[4]], &acts[4]),
        // Not a record of this image: nothing moves.
        to(&[&media[5]], &acts[0]),
    ];
    let notes = db.get_number_of_notes();
    let undos = db.get_undodb().undo_count();
    assert!(apply(&mut db, &moves).unwrap().is_some());
    assert_eq!(db.get_undodb().undo_count(), undos + 1);
    let text = |db: &DbGeneric, i: usize| of_citation(db, &acts[i]).map(|n| n.get());
    assert_eq!(text(&db, 0).as_deref(), Some("texte 0"));
    assert_eq!(of_citation(&db, &acts[0]).unwrap().handle, note);
    assert_eq!(text(&db, 1).as_deref(), Some("texte 2\n\ntexte 1"));
    assert_eq!(text(&db, 2), None);
    assert_eq!(text(&db, 3).as_deref(), Some("texte 3"));
    assert_eq!(text(&db, 4).as_deref(), Some("mon texte\n\ntexte 4"));
    for moved in &media[..5] {
        assert!(transcript(&db, moved).is_none());
    }
    assert_eq!(transcript(&db, &media[5]).unwrap().get(), "texte 5");
    // Two notes became one, and one went into another.
    assert_eq!(db.get_number_of_notes(), notes - 2);
    assert!(plan(&db).found.is_empty());
    assert_eq!(apply(&mut db, &moves).unwrap(), None);

    db.undo().unwrap();
    assert_eq!(db.get_number_of_notes(), notes);
    for (i, media) in media.iter().enumerate() {
        assert_eq!(transcript(&db, media).unwrap().get(), format!("texte {i}"));
    }
    assert_eq!(text(&db, 0), None);
    assert_eq!(text(&db, 4).as_deref(), Some("mon texte"));
}

/// The original and the translation of a record, as they are read.
fn both(db: &DbGeneric, citation: &str) -> (String, Option<String>) {
    let text = text(db, &on(citation)).expect("a text");
    (text.original, text.translation)
}

fn said(original: &str, translation: &str) -> (String, Option<String>) {
    (original.to_owned(), Some(translation.to_owned()))
}

/// A translation has its own note, of its own type, and leaves with it. One Undo brings both texts back.
#[test]
fn a_translation_has_its_own_note() {
    let mut db = example_db();
    let media = images(&db, 1).remove(0);
    let record = records(&mut db, &[("one", &[&media])]).remove(0);
    let notes = |db: &DbGeneric| {
        let citation = db.get_citation_from_handle(&record).unwrap();
        let notes = citation.note_list.iter();
        notes
            .map(|n| db.get_note_from_handle(n).unwrap())
            .collect::<Vec<_>>()
    };
    let write = |db: &mut DbGeneric, original: &str, translation: Option<&str>| {
        correct(db, &on(&record), None, original, translation).unwrap()
    };
    write(&mut db, "Op heden", Some(" Ce jour "));
    assert_eq!(both(&db, &record), said("Op heden", "Ce jour"));
    let types: Vec<String> = notes(&db)
        .iter()
        .map(|n| n.get_type().xml_str().to_string())
        .collect();
    assert_eq!(types, ["Transcript", "Translation"]);

    // The same texts write nothing; reading the handwriting again leaves the translation.
    assert_eq!(write(&mut db, "Op heden", Some("Ce jour")), None);
    keep_read(&mut db, &record, &["Op heden den".to_owned()]).unwrap();
    assert_eq!(both(&db, &record), said("Op heden den", "Ce jour"));
    write(&mut db, "Op heden", Some("En ce jour"));
    assert_eq!(notes(&db).len(), 2);
    db.undo().unwrap();
    assert_eq!(both(&db, &record), said("Op heden den", "Ce jour"));

    let count = db.get_number_of_notes();
    write(&mut db, "Op heden den", None);
    assert_eq!(both(&db, &record), ("Op heden den".to_owned(), None));
    assert_eq!(notes(&db).len(), 1);
    assert_eq!(db.get_number_of_notes(), count - 1);
    assert!(correct(&mut db, &on(&record), None, " ", Some("Ce jour")).is_err());
}

/// A text written with its translation in one note is read as two, and becomes two notes only when it is corrected; the translation is as private as the text.
#[test]
fn a_text_with_its_translation_is_split_when_corrected() {
    let mut db = example_db();
    let media = images(&db, 1).remove(0);
    let record = records(&mut db, &[("one", &[&media])]).remove(0);
    let mut note = Note::new("Op heden\n\n--- Traduction ---\n\nCe jour");
    note.set_type(NoteType::Transcript);
    note.private = true;
    db.with_txn::<_, saga_db::DbError>("note", |db, trans| {
        db.add_note(&mut note, trans, true)?;
        let mut citation = db.get_citation_from_handle(&record)?;
        citation.add_note(note.handle.clone().unwrap());
        db.commit_citation(&mut citation, trans, None);
        Ok(())
    })
    .unwrap();
    let count = db.get_number_of_notes();
    assert_eq!(both(&db, &record), said("Op heden", "Ce jour"));
    assert!(of_citation(&db, &record).unwrap().get().contains("---"));

    // A new reading of the image does not lose it.
    keep_read(&mut db, &record, &["Op heden den".to_owned()]).unwrap();
    assert_eq!(both(&db, &record), said("Op heden den", "Ce jour"));
    assert_eq!(of_citation(&db, &record).unwrap().get(), "Op heden den");
    assert_eq!(db.get_number_of_notes(), count + 1);
    let citation = db.get_citation_from_handle(&record).unwrap();
    let added = db.get_note_from_handle(&citation.note_list[1]).unwrap();
    assert!(added.private);
}

/// The translation of an image goes to its record with the text.
#[test]
fn a_translation_moves_with_its_text() {
    let mut db = example_db();
    let media = images(&db, 1).remove(0);
    let holder = Holder::Media(media.clone());
    correct(&mut db, &holder, None, "Op heden", Some("Ce jour")).unwrap();
    let record = records(&mut db, &[("one", &[&media])]).remove(0);
    let moves = [Move {
        media: vec![media.clone()],
        citation: record.clone(),
    }];
    apply(&mut db, &moves).unwrap();
    assert_eq!(both(&db, &record), said("Op heden", "Ce jour"));
    let image = db.get_media_from_handle(&media).unwrap();
    assert!(image.get_note_list().is_empty());
}
