//! "Add a record" (`saga_usecases::record_form`), on Gramps' example: the image, the source, the page, the event and the frame in one transaction, and a second record on the same image.

mod common;

use std::path::Path;

use common::{TempDir, example_db};
use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::eventtype::EventType;
use saga_model::mediabase::MediaBase;
use saga_model::sagatype::SagaType;
use saga_usecases::edit::{RecordFields, save_records};
use saga_usecases::media::RecordFile;
use saga_usecases::record_form::{
    FormImage, RecordEvent, RecordForm, RecordSource, add, events_of, last_source, suggested,
};

fn form(
    person: &str,
    event: RecordEvent,
    source: RecordSource,
    images: Vec<FormImage>,
) -> RecordForm {
    RecordForm {
        person: person.to_owned(),
        event,
        source,
        link: None,
        page: "page 3, record no. 8".to_owned(),
        confidence: Citation::CONF_NORMAL,
        note: String::new(),
        images,
        frames: Vec::new(),
    }
}

/// Two people without a picture, each with a birth.
fn people(db: &DbGeneric) -> Vec<(String, String)> {
    db.iter_people()
        .filter_map(Result::ok)
        .filter(|p| p.get_media_list().is_empty())
        .filter_map(|p| Some((p.handle.clone()?, p.get_birth_ref()?.r#ref.clone()?)))
        .take(2)
        .collect()
}

fn frames(db: &DbGeneric, person: &str) -> Vec<(String, Option<[i32; 4]>)> {
    let person = db.get_person_from_handle(person).unwrap();
    let list = person.get_media_list().iter();
    list.map(|r| (r.r#ref.clone().unwrap(), r.get_rectangle()))
        .collect()
}

#[test]
fn a_record_is_added_at_once_and_another_on_its_image() {
    let dir = TempDir::new("record-form");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let file = dir.file("register.jpg");
    std::fs::write(&file, b"\xFF\xD8\xFFa view").unwrap();
    let [(one, birth), (two, _)] = people(&db).try_into().unwrap();
    let count = |db: &DbGeneric| {
        (
            db.get_number_of_sources(),
            db.get_number_of_citations(),
            db.get_number_of_media(),
            db.get_number_of_events(),
        )
    };
    let before = count(&db);
    let images = vec![FormImage::File(RecordFile::Chosen(file.clone()))];
    let source = RecordSource::Title("Register of Valbrune".to_owned());
    let mut first = form(&one, RecordEvent::Known(birth.clone()), source, images);
    first.note = "Read with care".to_owned();
    first.frames = vec![(0, [10, 20, 60, 50])];
    let added = add(&mut db, &first, &Wording::default()).unwrap().unwrap();
    assert_eq!(
        count(&db),
        (before.0 + 1, before.1 + 1, before.2 + 1, before.3)
    );
    let citation = db.get_citation_from_handle(&added.citation).unwrap();
    assert_eq!(citation.page, "page 3, record no. 8");
    assert_eq!(citation.note_list.len(), 1);
    let media = added.media[0].clone();
    assert_eq!(citation.media_list[0].r#ref.as_ref(), Some(&media));
    let event = db.get_event_from_handle(&birth).unwrap();
    assert!(event.citation_list.contains(&added.citation));
    assert_eq!(frames(&db, &one), [(media.clone(), Some([10, 20, 60, 50]))]);

    // What the image says of the next record: its register and its page, not the number.
    let source = citation.source_handle.unwrap();
    assert_eq!(
        suggested(&db, &media),
        Some((source.clone(), "page 3".to_owned()))
    );
    assert_eq!(last_source(&db), Some(source.clone()));

    // Another record on this view, by the image itself or by a copy of its file: a new event, the same media object.
    let copy = dir.file("downloaded again.jpg");
    std::fs::copy(&file, &copy).unwrap();
    for images in [
        vec![FormImage::Tree(media.clone())],
        vec![FormImage::File(RecordFile::Chosen(copy))],
    ] {
        let events = events_of(&db, &two).len();
        let kind = RecordEvent::New(EventType::BURIAL);
        let mut second = form(&two, kind, RecordSource::Tree(source.clone()), images);
        second.frames = vec![(0, [10, 55, 60, 90])];
        let added = add(&mut db, &second, &Wording::default()).unwrap().unwrap();
        assert_eq!(added.media, std::slice::from_ref(&media));
        assert_eq!(events_of(&db, &two).len(), events + 1);
        let new = db.get_event_from_handle(&added.event).unwrap();
        assert_eq!(new.r#type.value(), EventType::BURIAL);
        assert_eq!(frames(&db, &two), [(media.clone(), Some([10, 55, 60, 90]))]);
        db.undo().unwrap();
        assert_eq!(events_of(&db, &two).len(), events);
        assert!(frames(&db, &two).is_empty());
    }
    db.undo().unwrap();
    assert_eq!(count(&db), before);
    assert!(Path::new(&file).is_file());
}

/// A record over two images: each keeps its frame, on the record and on the person, whichever order they were drawn in; a place without an image is left out.
#[test]
fn a_record_is_framed_on_each_of_its_images() {
    let dir = TempDir::new("record-frames");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let (person, birth) = people(&db).remove(0);
    let files = ["one", "two"].map(|name| {
        let file = dir.file(&format!("{name}.jpg"));
        std::fs::write(&file, [b"\xFF\xD8\xFF", name.as_bytes()].concat()).unwrap();
        FormImage::File(RecordFile::Chosen(file))
    });
    let source = RecordSource::Title("Register of Valbrune".to_owned());
    let images = files.to_vec();
    let mut record = form(&person, RecordEvent::Known(birth), source, images);
    let (first, second) = ([50, 60, 100, 95], [0, 5, 45, 25]);
    record.frames = vec![(1, second), (0, first), (2, [1, 1, 9, 9])];
    let added = add(&mut db, &record, &Wording::default()).unwrap().unwrap();
    let citation = db.get_citation_from_handle(&added.citation).unwrap();
    let on_record: Vec<_> = citation.media_list.iter().map(|r| r.rect).collect();
    assert_eq!(on_record, [Some(first), Some(second)]);
    let on_person = frames(&db, &person);
    assert_eq!(on_person.len(), 2);
    for framed in [(0, first), (1, second)] {
        let framed = (added.media[framed.0].clone(), Some(framed.1));
        assert!(on_person.contains(&framed));
    }
}

/// A record that goes on over the page of an image of the tree, then on a new file and on a PDF put after it: the images keep their order, the second frame of the page is on the record alone, and the person has one reference to each image.
#[test]
fn a_record_goes_on_over_the_page_and_on_other_images() {
    let dir = TempDir::new("record-rest");
    let mut db = example_db();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let (person, birth) = people(&db).remove(0);
    let file = |name: &str| {
        let file = dir.file(name);
        std::fs::write(&file, [b"\xFF\xD8\xFF", name.as_bytes()].concat()).unwrap();
        FormImage::File(RecordFile::Chosen(file))
    };
    let known = db.iter_media().next().unwrap().unwrap().handle.unwrap();
    let images = vec![
        file("before.jpg"),
        FormImage::Tree(known.clone()),
        file("after.jpg"),
    ];
    let source = RecordSource::Title("Register of Valbrune".to_owned());
    let mut record = form(&person, RecordEvent::Known(birth), source, images);
    let (start, end, next) = ([50, 60, 100, 95], [0, 5, 45, 25], [0, 0, 50, 20]);
    // The whole image is no frame.
    record.frames = vec![(1, start), (1, end), (2, next), (0, [0, 0, 100, 100])];
    let added = add(&mut db, &record, &Wording::default()).unwrap().unwrap();
    assert_eq!(added.media.len(), 3);
    assert_eq!(added.media[1], known);
    let citation = db.get_citation_from_handle(&added.citation).unwrap();
    let of = |i: usize| added.media[i].clone();
    let references: Vec<_> = citation
        .media_list
        .iter()
        .map(|r| (r.r#ref.clone().unwrap(), r.get_rectangle()))
        .collect();
    assert_eq!(
        references,
        [
            (of(0), None),
            (of(1), Some(start)),
            (of(1), Some(end)),
            (of(2), Some(next)),
        ]
    );
    assert_eq!(
        frames(&db, &person),
        [(of(1), Some(start)), (of(2), Some(next))]
    );
}

/// A record by its web address: the register it names, the view it gives unless the user wrote another page, and the address as a note, whatever the source chosen.
#[test]
fn a_record_by_its_link() {
    let mut db = example_db();
    let (person, birth) = people(&db).remove(0);
    let link = "https://archives.example.org/register/12";
    let of = |source, page: &str| RecordForm {
        link: Some(link.to_owned()),
        page: page.to_owned(),
        ..form(
            &person,
            RecordEvent::Known(birth.clone()),
            source,
            Vec::new(),
        )
    };
    let known = last_source(&db).unwrap();
    for (source, page) in [
        (RecordSource::Link, "page 4"),
        (RecordSource::Tree(known.clone()), "page 5"),
    ] {
        let added = add(&mut db, &of(source.clone(), page), &Wording::default());
        let added = added.unwrap().unwrap();
        let citation = db.get_citation_from_handle(&added.citation).unwrap();
        assert_eq!(citation.page, page);
        assert_eq!(
            saga_calc::tool::duplicaterecords::addresses(&db, &citation),
            [link]
        );
        let cited = citation.source_handle.unwrap();
        assert_eq!(cited == known, source != RecordSource::Link);
    }
    let mut bad = of(RecordSource::Link, "");
    bad.link = Some("not a link".to_owned());
    let citations = db.get_number_of_citations();
    assert!(add(&mut db, &bad, &Wording::default()).is_err());
    assert_eq!(db.get_number_of_citations(), citations);
}

/// The pages and numbers of several records in one transaction; nothing is written when nothing changes, and what the page says besides stays.
#[test]
fn the_pages_of_several_records() {
    let mut db = example_db();
    let handles: Vec<String> = db
        .iter_citations()
        .filter_map(Result::ok)
        .filter_map(|c| c.handle)
        .take(2)
        .collect();
    let page = |db: &DbGeneric, i: usize| db.get_citation_from_handle(&handles[i]).unwrap().page;
    let before = page(&db, 1);
    let asked = |numbers: [&str; 2]| {
        let both = handles.iter().zip(numbers);
        both.map(|(h, n)| RecordFields {
            citation: h.clone(),
            place: "view 12".to_owned(),
            number: n.to_owned(),
            address: String::new(),
        })
        .collect::<Vec<_>>()
    };
    assert!(save_records(&mut db, &asked(["3", ""])).unwrap().is_some());
    assert_eq!(page(&db, 0), "view 12, record no. 3");
    assert_eq!(page(&db, 1), "view 12");
    assert!(save_records(&mut db, &asked(["3", ""])).unwrap().is_none());
    db.undo().unwrap();
    assert_eq!(page(&db, 1), before);
}

/// The web address of a record, typed beside its image: a link of its citation, once, taken back with the page by one Undo; what is not an address writes nothing.
#[test]
fn the_link_of_a_record() {
    let mut db = example_db();
    let mut citations = db.iter_citations().filter_map(Result::ok);
    let before = citations.next().unwrap();
    drop(citations);
    let handle = before.handle.clone().unwrap();
    let mut record = RecordFields {
        citation: handle.clone(),
        place: "view 12".to_owned(),
        number: "3".to_owned(),
        address: "view 12 of the register".to_owned(),
    };
    let now = |db: &DbGeneric| db.get_citation_from_handle(&handle).unwrap();
    assert!(save_records(&mut db, std::slice::from_ref(&record)).is_err());
    assert_eq!(now(&db), before);

    record.address = " https://archives.example.org/register/12 ".to_owned();
    let saved = save_records(&mut db, std::slice::from_ref(&record)).unwrap();
    assert!(saved.is_some());
    let links = saga_usecases::citation_links::of(&db, &now(&db));
    assert!(links.contains(&"https://archives.example.org/register/12".to_owned()));
    assert_eq!(now(&db).page, "view 12, record no. 3");
    // It has this link already.
    let again = save_records(&mut db, std::slice::from_ref(&record)).unwrap();
    assert!(again.is_none());
    db.undo().unwrap();
    assert_eq!(now(&db), before);
}
