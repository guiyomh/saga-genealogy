//! "Find duplicate records", a Saga addition (`saga_calc::tool::duplicaterecords`), on a synthetic tree.

mod common;

use saga_calc::tool::duplicaterecords::{GroupKind, RecordGroup, find, merge};
use saga_date::date::Date;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surname::Surname;

struct Tree {
    db: DbGeneric,
    source: Handle,
}

impl Tree {
    fn new() -> Self {
        let mut db = DbGeneric::new();
        let mut source = Source::new();
        source.title = "Registre, 1912–1945".into();
        let source = db
            .with_txn("source", |db, trans| {
                db.add_source(&mut source, trans, true)
            })
            .unwrap();
        Tree { db, source }
    }

    fn citation(&mut self, page: &str) -> Handle {
        let mut citation = Citation::new();
        citation.page = page.into();
        citation.source_handle = Some(self.source.clone());
        self.db
            .with_txn("citation", |db, trans| {
                db.add_citation(&mut citation, trans, true)
            })
            .unwrap()
    }

    /// A person with an event of this type and year, which these citations prove.
    fn person(&mut self, first: &str, kind: i32, year: i64, citations: &[&Handle]) -> Handle {
        let mut event = Event::new();
        event.r#type = EventType::from_value(kind);
        event.set_date_object(date(year));
        for c in citations {
            event.add_citation((*c).clone());
        }
        let mut person = Person::new();
        let mut name = Name::new();
        name.set_first_name(first);
        let mut surname = Surname::new();
        surname.set_surname("Martin");
        name.surname_list = vec![surname];
        person.primary_name = name;
        self.db
            .with_txn("person", |db, trans| {
                let mut reference = EventRef::new();
                reference.r#ref = Some(db.add_event(&mut event, trans, true)?);
                person.event_ref_list.push(reference);
                db.add_person(&mut person, trans, true)
            })
            .unwrap()
    }

    fn note(&mut self, citation: &Handle, text: &str) -> Handle {
        let mut note = Note::new(text);
        let mut citation = self.db.get_citation_from_handle(citation).unwrap();
        self.db
            .with_txn("note", |db, trans| {
                let handle = db.add_note(&mut note, trans, true)?;
                citation.note_list.push(handle.clone());
                db.commit_citation(&mut citation, trans, None);
                Ok::<_, saga_db::DbError>(handle)
            })
            .unwrap()
    }
}

fn date(year: i64) -> Date {
    saga_date::datehandler::parse(&year.to_string())
}

fn shape(groups: &[RecordGroup]) -> Vec<(GroupKind, Vec<Handle>)> {
    groups
        .iter()
        .map(|g| {
            let mut handles: Vec<Handle> = g.citations.iter().map(|c| c.handle.clone()).collect();
            handles.sort();
            (g.kind, handles)
        })
        .collect()
}

fn sorted(handles: &[&Handle]) -> Vec<Handle> {
    let mut handles: Vec<Handle> = handles.iter().map(|h| (*h).clone()).collect();
    handles.sort();
    handles
}

#[test]
fn same_number_kind_and_year_is_the_same_record() {
    let mut t = Tree::new();
    let a = t.citation("vue 122, acte n° 3");
    let b = t.citation("vue 122, acte 3");
    t.person("Jean", EventType::BIRTH, 1912, &[&a]);
    t.person("Jean", EventType::BAPTISM, 1912, &[&b]);
    assert_eq!(shape(&find(&t.db)), [(GroupKind::Same, sorted(&[&a, &b]))]);
}

/// The numbers start again each year and for each kind of record.
#[test]
fn another_year_or_kind_on_another_view_is_another_record() {
    let mut t = Tree::new();
    let birth = t.citation("vue 122, acte n° 3");
    let death = t.citation("vue 300, acte n° 3");
    let later = t.citation("vue 140, acte n° 3");
    let other = t.citation("vue 122, acte n° 4");
    t.person("Jean", EventType::BIRTH, 1912, &[&birth]);
    t.person("Paul", EventType::DEATH, 1912, &[&death]);
    t.person("Louis", EventType::BIRTH, 1913, &[&later]);
    t.person("Marc", EventType::BIRTH, 1912, &[&other]);
    assert_eq!(shape(&find(&t.db)), []);
}

#[test]
fn what_differs_is_doubtful() {
    let mut t = Tree::new();
    // The same view and number, one a birth and one a death: a typing error, perhaps.
    let a = t.citation("vue 122, acte n° 3");
    let b = t.citation("vue 122, acte n° 3");
    t.person("Jean", EventType::BIRTH, 1912, &[&a]);
    t.person("Paul", EventType::DEATH, 1912, &[&b]);
    assert_eq!(
        shape(&find(&t.db)),
        [(GroupKind::Doubtful, sorted(&[&a, &b]))]
    );
}

#[test]
fn a_missing_number_shows_the_view_and_an_empty_page_nothing() {
    let mut t = Tree::new();
    let a = t.citation("vue 122");
    let b = t.citation("Vue 122");
    let c = t.citation("vue 122, acte n° 3");
    t.citation("vue 123");
    t.citation("");
    t.citation("");
    let groups = find(&t.db);
    assert_eq!(
        shape(&groups),
        [(GroupKind::NoNumber, sorted(&[&a, &b, &c]))]
    );
    // The one with a number comes first: it is the one kept.
    assert_eq!(groups[0].citations[0].handle, c);
}

/// Gramps' "Merge Citations" makes one citation of those that have no page (2,824 of them in its example tree); this tool proposes none.
#[test]
fn the_example_tree_has_no_duplicate_record() {
    let groups = find(common::shared_example_db());
    // Two pages that follow each other, for one birth, are proposed as one record: nothing else is.
    let ids: Vec<(GroupKind, Vec<&str>)> = groups
        .iter()
        .map(|g| {
            let ids = g.citations.iter().map(|c| c.saga_id.as_str()).collect();
            (g.kind, ids)
        })
        .collect();
    assert_eq!(ids, [(GroupKind::Pages, vec!["C2844", "C2845"])]);
}

#[test]
fn a_merge_keeps_everything_and_is_one_undo() {
    let mut t = Tree::new();
    let a = t.citation("vue 122, acte n° 3");
    let b = t.citation("vue 122");
    let c = t.citation("vue 122");
    let person = t.person("Jean", EventType::BIRTH, 1912, &[&b, &c]);
    let link = t.note(&a, "https://example.org/3");
    let same_link = t.note(&b, "https://example.org/3");
    let remark = t.note(&c, "Mention marginale");
    let mut dated = t.db.get_citation_from_handle(&c).unwrap();
    dated.set_date_object(date(1912));
    t.db.with_txn("date", |db, trans| {
        db.commit_citation(&mut dated, trans, None);
        Ok::<_, saga_db::DbError>(())
    })
    .unwrap();

    // The same citation in two lists: the second follows it to the one kept.
    let lists = [vec![a.clone(), b.clone()], vec![b.clone(), c.clone()]];
    assert_eq!(merge(&mut t.db, &lists, "Merge").unwrap(), 2);
    assert_eq!(t.db.get_number_of_citations(), 1);
    let kept = t.db.get_citation_from_handle(&a).unwrap();
    assert_eq!(kept.page, "vue 122, acte n° 3");
    assert_eq!(kept.date().get_year(), 1912);
    assert_eq!(kept.note_list, [link, remark]);
    assert!(t.db.get_note_from_handle(&same_link).is_err());
    let event = t.db.get_person_from_handle(&person).unwrap().event_ref_list[0]
        .r#ref
        .clone()
        .unwrap();
    let event = t.db.get_event_from_handle(&event).unwrap();
    assert_eq!(event.citation_list, std::slice::from_ref(&a));

    assert!(t.db.undo().unwrap());
    assert_eq!(t.db.get_number_of_citations(), 3);
    assert!(t.db.get_note_from_handle(&same_link).is_ok());
}

/// The number of the citation that goes is not lost when the one kept has none.
#[test]
fn a_merge_takes_the_number_the_one_kept_lacks() {
    let mut t = Tree::new();
    let a = t.citation("vue 122");
    let b = t.citation("vue 122, acte n° 3");
    merge(&mut t.db, &[vec![a.clone(), b]], "Merge").unwrap();
    assert_eq!(
        t.db.get_citation_from_handle(&a).unwrap().page,
        "vue 122, acte n° 3"
    );
}

#[test]
fn a_merge_across_sources_is_refused_and_leaves_nothing() {
    let mut t = Tree::new();
    let a = t.citation("vue 1, acte n° 3");
    let b = t.citation("vue 1, acte n° 3");
    let mut source = Source::new();
    t.source =
        t.db.with_txn("source", |db, trans| {
            db.add_source(&mut source, trans, true)
        })
        .unwrap();
    let c = t.citation("vue 1, acte n° 3");
    assert!(merge(&mut t.db, &[vec![a, b, c]], "Merge").is_err());
    assert_eq!(t.db.get_number_of_citations(), 3);
}

/// A page of a web site cited again and again is one reference; two people of the same name have two links.
#[test]
fn the_same_link_is_the_same_page() {
    let mut t = Tree::new();
    let cited: Vec<Handle> = (0..5).map(|_| t.citation("jean martin")).collect();
    for (citation, link) in cited.iter().zip([0, 0, 2, 2, 5]) {
        t.note(
            citation,
            &format!("https://example.org/tree?p=jean&oc={link}"),
        );
    }
    let mut expected = [
        (GroupKind::SameLink, sorted(&[&cited[0], &cited[1]])),
        (GroupKind::SameLink, sorted(&[&cited[2], &cited[3]])),
    ];
    let mut found = shape(&find(&t.db));
    found.sort_by(|a, b| a.1.cmp(&b.1));
    expected.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(found, expected);
    // A view of a register holds several records: the same link says nothing there.
    let a = t.citation("vue 122");
    let b = t.citation("vue 122");
    t.note(&a, "https://example.org/ark/122");
    t.note(&b, "https://example.org/ark/122");
    let found = shape(&find(&t.db));
    assert!(found.contains(&(GroupKind::NoNumber, sorted(&[&a, &b]))));
}

/// A record over two views, a citation for each, becomes one citation that names both.
#[test]
fn a_record_over_several_views_becomes_one_citation() {
    let mut t = Tree::new();
    let second = t.citation("vue 63");
    let first = t.citation("vue 62");
    let far = t.citation("vue 70");
    let other = t.citation("vue 64");
    t.person("Jean", EventType::MARRIAGE, 1837, &[&second, &first, &far]);
    t.person("Paul", EventType::MARRIAGE, 1837, &[&other]);
    let link_1 = t.note(&first, "https://example.org/62");
    let link_2 = t.note(&second, "https://example.org/63");
    let groups = find(&t.db);
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].kind, GroupKind::Pages);
    let list: Vec<Handle> = groups[0]
        .citations
        .iter()
        .map(|c| c.handle.clone())
        .collect();
    assert_eq!(list, [first.clone(), second.clone()]);

    // Whatever the order asked, the first view is the one kept.
    merge(&mut t.db, &[vec![second.clone(), first.clone()]], "Merge").unwrap();
    let kept = t.db.get_citation_from_handle(&first).unwrap();
    assert_eq!(kept.page, "vue 62-63");
    assert_eq!(kept.note_list, [link_1, link_2]);
    assert!(t.db.get_citation_from_handle(&second).is_err());
    assert_eq!(find(&t.db), []);
    assert!(t.db.undo().unwrap());
    assert_eq!(
        t.db.get_citation_from_handle(&first).unwrap().page,
        "vue 62"
    );
}
