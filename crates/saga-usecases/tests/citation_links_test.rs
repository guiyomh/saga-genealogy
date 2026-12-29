//! The web links of a citation (`saga_usecases::citation_links`).

use saga_db::generic::{DbError, DbGeneric};
use saga_model::citation::Citation;
use saga_model::note::Note;
use saga_usecases::citation_links;

const ADDRESS: &str = "https://archives.example.org/ark:/1/abc/12";

/// A citation with one note, of this text.
fn tree(text: &str) -> (DbGeneric, Citation) {
    let mut db = DbGeneric::new();
    let mut citation = Citation::new();
    db.with_txn("Fixture", |db, trans| -> Result<(), DbError> {
        let note = db.add_note(&mut Note::new(text), trans, true)?;
        citation.note_list.push(note);
        db.add_citation(&mut citation, trans, true)?;
        Ok(())
    })
    .expect("fixture");
    (db, citation)
}

fn add(db: &mut DbGeneric, citation: &mut Citation) {
    db.with_txn("Link", |db, trans| -> Result<(), DbError> {
        citation_links::add(db, citation, ADDRESS, trans)?;
        db.commit_citation(citation, trans, None);
        Ok(())
    })
    .expect("link");
}

/// An address typed in a note opens nothing until it is a link: it becomes one there, without a second note, and the text stays.
#[test]
fn an_address_already_written_becomes_a_link() {
    let text = format!("Relevé à vérifier : {ADDRESS}, page de gauche");
    let (mut db, mut citation) = tree(&text);
    assert!(citation_links::of(&db, &citation).is_empty());
    for _ in 0..2 {
        add(&mut db, &mut citation);
        assert_eq!(citation_links::of(&db, &citation), [ADDRESS]);
        assert_eq!(citation.note_list.len(), 1);
    }
    let note = db.get_note_from_handle(&citation.note_list[0]).unwrap();
    assert_eq!(note.get(), text);
    assert_eq!(note.text.tags.len(), 1);
    let (start, end) = note.text.tags[0].ranges[0];
    let linked: String = text
        .chars()
        .skip(start as usize)
        .take((end - start) as usize)
        .collect();
    assert_eq!(linked, ADDRESS);
}

/// The address of another view of the register is another link: the note is left alone.
#[test]
fn another_address_is_added_beside_the_notes() {
    let text = format!("{ADDRESS}3");
    let (mut db, mut citation) = tree(&text);
    add(&mut db, &mut citation);
    assert_eq!(citation.note_list.len(), 2);
    let note = db.get_note_from_handle(&citation.note_list[0]).unwrap();
    assert_eq!(note.get(), text);
    assert!(note.text.tags.is_empty());
}
