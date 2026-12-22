//! The editors in the main window, headless (`saga_app::editor`): the D7 event editor and the date field, on example.gramps.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::datefield::{self, Qualifier};
use saga_app::edit::EventTarget;
use saga_app::editor::{EditorEvent, EventEditor, EventRequest};
use saga_app::family_editor::{FamilyEditor, FamilyRequest, Slot};
use saga_app::person_editor::{OpenNote, PersonEditor};
use saga_app::record_editor::{NewRepository, Record, RecordEditor};
use saga_app::reorder_editor::List;
use saga_app::session;
use saga_app::shell::{OpenEditor, Workspace};
use saga_date::date::{Modifier, Quality};
use saga_model::citationbase::CitationBase;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::grampstype::GrampsType;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::placebase::PlaceBase;
use saga_model::surnamebase::SurnameBase;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// The window on example.gramps, with the home person shown.
async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir, String) {
    init(cx);
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            cx.open_window(Default::default(), |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    let home = tree.db.get_default_handle().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    (workspace, cx, dir, home)
}

fn event_editor(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<EventEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Event(e)) => e.clone(),
        _ => panic!("no event editor"),
    })
}

/// The date line says how the text is understood, and the chips change the modifier and the quality.
#[gpui::test]
fn date_field(cx: &mut TestAppContext) {
    init(cx);
    assert_eq!(datefield::understood(""), None);
    let line = datefield::understood("3 March 1850").unwrap();
    assert!(line.starts_with("Understood as: "), "{line}");
    assert!(
        line.contains("Gregorian") && line.ends_with("Regular"),
        "{line}"
    );
    assert_eq!(
        datefield::understood("the day after the storm").unwrap(),
        "Not understood: kept as text"
    );
    let about = datefield::apply("1850", Qualifier::Modifier(Modifier::About));
    assert!(
        datefield::is_on(&about, Qualifier::Modifier(Modifier::About)),
        "{about}"
    );
    let estimated = datefield::apply(&about, Qualifier::Quality(Quality::Estimated));
    assert!(
        datefield::is_on(&estimated, Qualifier::Quality(Quality::Estimated)),
        "{estimated}"
    );
    assert!(
        datefield::is_on(&estimated, Qualifier::Modifier(Modifier::About)),
        "{estimated}"
    );
    let back = datefield::apply(&estimated, Qualifier::Quality(Quality::Estimated));
    assert!(
        !datefield::is_on(&back, Qualifier::Quality(Quality::Estimated)),
        "{back}"
    );
    assert_eq!(
        datefield::apply("the storm", Qualifier::Modifier(Modifier::About)),
        "the storm"
    );
}

/// A new burial of the home person, with a date, a place and a citation: one transaction, the reference on the person, Undo names it; an edited event keeps its reference; a closed editor is kept as a draft and Cancel forgets it.
#[gpui::test]
async fn new_event_with_citation(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-event").await;
    let before = workspace.read_with(&cx, |ws, _| ws.tree().unwrap().db.get_number_of_events());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    let editor = event_editor(&workspace, &cx);
    let (place, source) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let place = db.iter_places().next().unwrap().unwrap();
        let source = db.iter_sources().next().unwrap().unwrap();
        (place.handle.unwrap(), source.handle.unwrap())
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_type(EventType::BURIAL, cx);
        e.set_date_text("12 June 1901", window, cx);
        e.set_place(Some((place.clone(), "a place".into())), cx);
        e.set_source(Some((source.clone(), "a source".into())), cx);
    });
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_events(), before + 1);
        let person = db.get_person_from_handle(&home).unwrap();
        let last = person.get_event_ref_list().last().unwrap();
        let event = db
            .get_event_from_handle(last.r#ref.as_ref().unwrap())
            .unwrap();
        assert_eq!(event.get_type().value(), EventType::BURIAL);
        assert_eq!(event.get_place_handle(), &place);
        assert_eq!(event.get_citation_list().len(), 1);
        let citation = db
            .get_citation_from_handle(&event.get_citation_list()[0])
            .unwrap();
        assert_eq!(citation.get_reference_handle(), Some(&source));
        assert_eq!(ws.undo_labels().0.as_deref(), Some("Undo Add Event"));
    });

    // An event of the tree: the description changes, the reference stays.
    let event = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_person_from_handle(&home)
            .unwrap()
            .get_event_ref_list()[0]
            .r#ref
            .clone()
            .unwrap()
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(
            EventTarget::Person(home.clone()),
            Some(event.clone()),
            window,
            cx,
        )
    });
    let editor = event_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| cx.emit(EditorEvent::Dismiss));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        assert_eq!(ws.draft_count(), 1);
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(
            EventTarget::Person(home.clone()),
            Some(event.clone()),
            window,
            cx,
        )
    });
    assert_eq!(
        event_editor(&workspace, &cx),
        editor,
        "the draft comes back"
    );
    editor.update(&mut cx, |_, cx| cx.emit(EditorEvent::Cancel));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.draft_count(), 0));

    // A refused save stays in the editor with Gramps' message.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    let editor = event_editor(&workspace, &cx);
    let used = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .iter_events()
            .next()
            .unwrap()
            .unwrap()
            .gramps_id
            .unwrap()
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_type(EventType::DEATH, cx);
        e.set_gramps_id(&used, window, cx);
    });
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(ws.editor().is_some()));
    assert_eq!(
        editor.read_with(&cx, |e, _| e.error().map(|(t, _)| t.clone())),
        Some("Cannot save event. ID already exists.".to_owned())
    );
}

fn person_editor(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<PersonEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Person(e)) => e.clone(),
        _ => panic!("no person editor"),
    })
}

/// A new person: the given name guesses the gender; an unknown gender asks Gramps' `GenderDialog`; an empty person is refused; the new note is saved and linked.
#[gpui::test]
async fn new_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-person").await;
    let count = |workspace: &Entity<Workspace>, cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_people())
    };
    let before = count(&workspace, &cx);

    // Refused: no data.
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let editor = person_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    assert_eq!(
        editor.read_with(&cx, |e, _| e.error().map(|(t, _)| t.clone())),
        Some("Cannot save person".to_owned())
    );

    // The given name guesses the gender: no question.
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Lewis", window, cx);
        e.set_field("surname", "Testman", window, cx);
        e.given_left("Lewis", cx);
        e.set_new_note("A synthetic note.", window, cx);
    });
    assert_eq!(editor.read_with(&cx, |e, _| e.gender), Person::MALE);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: true })
    });
    cx.run_until_parked();
    assert!(!cx.has_pending_prompt());
    assert_eq!(count(&workspace, &cx), before + 1);
    let lewis = workspace.read_with(&cx, |ws, _| ws.selected().unwrap().to_owned());
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&lewis).unwrap();
        assert_eq!(person.primary_name.get_first_name(), "Lewis");
        assert_eq!(person.gender, Person::MALE);
        let note = db.get_note_from_handle(&person.note_list()[0]).unwrap();
        assert_eq!(note.get(), "A synthetic note.");
    });

    // "Save and add another" opened a new editor: an unknown name asks the gender.
    let editor = person_editor(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Qwyzzt", window, cx);
        e.given_left("Qwyzzt", cx);
    });
    assert_eq!(editor.read_with(&cx, |e, _| e.gender), Person::UNKNOWN);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Female");
    cx.run_until_parked();
    assert_eq!(count(&workspace, &cx), before + 2);
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(ws.selected().unwrap()).unwrap();
        assert_eq!(person.gender, Person::FEMALE);
    });

    // Editing a person of the tree: the given name does not guess.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(lewis.clone()), window, cx)
    });
    let editor = person_editor(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Mary", window, cx);
        e.given_left("Mary", cx);
    });
    assert_eq!(editor.read_with(&cx, |e, _| e.gender), Person::MALE);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(
            db.get_person_from_handle(&lewis)
                .unwrap()
                .primary_name
                .get_first_name(),
            "Mary"
        );
        assert_eq!(
            ws.undo_labels().0.unwrap(),
            "Undo Edit Person (Testman, Mary)"
        );
    });
}

fn family_editor(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<FamilyEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Family(e)) => e.clone(),
        _ => panic!("no family editor"),
    })
}

/// "Add the father" of the tree's menu: the family editor with the person editor over it, the guessed surname, the new father back in the family, one new family; then a family's children reordered, and a family event added from the family editor and kept when the family is saved.
#[gpui::test]
async fn families(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-family").await;
    let (orphan, surname, families) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db
            .iter_people()
            .filter_map(Result::ok)
            .find(|p| {
                p.get_parent_family_handle_list().is_empty()
                    && !p.primary_name.get_surname_list().is_empty()
            })
            .unwrap();
        let surname = person.primary_name.get_surname_list()[0]
            .get_surname()
            .to_owned();
        (person.handle.unwrap(), surname, db.get_number_of_families())
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_parent(&orphan, Slot::Father, window, cx)
    });
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 2);
    let person = person_editor(&workspace, &cx);
    let guessed = person.read_with(&cx, |e, cx| e.person(cx));
    assert_eq!(guessed.gender, Person::MALE);
    assert_eq!(
        guessed.primary_name.get_surname_list()[0].get_surname(),
        surname
    );
    person.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Lewis", window, cx)
    });
    person.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 1);
    let family = family_editor(&workspace, &cx);
    let father = family
        .read_with(&cx, |e, _| e.father.clone())
        .expect("the new father is in the family");
    family.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.editor_depth(), 0);
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_families(), families + 1);
        let child = db.get_person_from_handle(&orphan).unwrap();
        let parents = db
            .get_family_from_handle(&child.get_parent_family_handle_list()[0])
            .unwrap();
        assert_eq!(parents.get_father_handle(), Some(&father.0));
        assert_eq!(ws.undo_labels().0.as_deref(), Some("Undo Add Family"));
    });

    // Reorder the children of a family that has three or more.
    let big = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_families()
            .filter_map(Result::ok)
            .find(|f| f.get_child_ref_list().len() >= 3)
            .unwrap()
    });
    let order: Vec<_> = big
        .get_child_ref_list()
        .iter()
        .map(|r| r.r#ref.clone().unwrap())
        .collect();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_family(big.handle.clone(), window, cx)
    });
    let family = family_editor(&workspace, &cx);
    family.update(&mut cx, |e, cx| e.move_child(0, 2, cx));

    // A marriage added from the family editor stays when the family is saved.
    family.update(&mut cx, |_, cx| cx.emit(FamilyRequest::Event(None)));
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 2);
    let event = event_editor(&workspace, &cx);
    event.update_in(&mut cx, |e, window, cx| {
        e.set_type(EventType::MARRIAGE, cx);
        e.set_date_text("1901", window, cx);
    });
    event.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 1);
    family.update(&mut cx, |_, cx| {
        cx.emit(EditorEvent::Save { another: false })
    });
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.editor_depth(), 0);
        let db = &ws.tree().unwrap().db;
        let saved = db
            .get_family_from_handle(big.handle.as_ref().unwrap())
            .unwrap();
        let now: Vec<_> = saved
            .get_child_ref_list()
            .iter()
            .map(|r| r.r#ref.clone().unwrap())
            .collect();
        assert_eq!(now[2], order[0]);
        assert_eq!(now[0], order[1]);
        assert_eq!(
            saved.get_event_ref_list().len(),
            big.get_event_ref_list().len() + 1
        );
    });
}

fn record_editor(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<RecordEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Record(e)) => e.clone(),
        _ => panic!("no record editor"),
    })
}

fn save(editor: &Entity<impl gpui::EventEmitter<EditorEvent>>, cx: &mut VisualTestContext) {
    editor.update(cx, |_, cx| cx.emit(EditorEvent::Save { another: false }));
    cx.run_until_parked();
}

/// From D7: a new place under another, a new source with a new repository, then the citation of the event edited; from the person editor, a note edited.
#[gpui::test]
async fn records(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-records").await;
    let depth = |workspace: &Entity<Workspace>, cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.editor_depth())
    };
    let enclosing = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_places().next().unwrap().unwrap().handle.unwrap()
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    let event = event_editor(&workspace, &cx);
    event.update(&mut cx, |e, cx| e.set_type(EventType::RESIDENCE, cx));

    // A new place, enclosed by a place of the tree.
    event.update(&mut cx, |_, cx| cx.emit(EventRequest::NewPlace));
    cx.run_until_parked();
    assert_eq!(depth(&workspace, &cx), 2);
    let place = record_editor(&workspace, &cx);
    save(&place, &mut cx);
    assert_eq!(
        place.read_with(&cx, |e, _| e.error().map(|(t, _)| t.clone())),
        Some("Cannot save place. Name not entered.".to_owned())
    );
    place.update_in(&mut cx, |e, window, cx| {
        e.set_field("name", "Synthville", window, cx);
        e.kind = saga_model::placetype::PlaceType::VILLAGE;
        e.set_link(Some((enclosing.clone(), "x".into())), window, cx);
    });
    save(&place, &mut cx);
    assert_eq!(depth(&workspace, &cx), 1);
    let new_place = event
        .read_with(&cx, |e, _| e.place.clone())
        .expect("the new place is chosen");
    assert!(new_place.1.starts_with("Synthville"), "{}", new_place.1);

    // A new source, with a new repository.
    event.update(&mut cx, |_, cx| cx.emit(EventRequest::NewSource));
    cx.run_until_parked();
    let source = record_editor(&workspace, &cx);
    source.update_in(&mut cx, |e, window, cx| {
        e.set_field("title", "Synthetic register", window, cx)
    });
    source.update(&mut cx, |_, cx| cx.emit(NewRepository));
    cx.run_until_parked();
    assert_eq!(depth(&workspace, &cx), 3);
    let repository = record_editor(&workspace, &cx);
    repository.update_in(&mut cx, |e, window, cx| {
        e.set_field("name", "Synthetic archive", window, cx)
    });
    save(&repository, &mut cx);
    assert_eq!(depth(&workspace, &cx), 2);
    let repositories = source.read_with(&cx, |e, cx| match e.result(cx) {
        Record::Source(s) => s.reporef_list.len(),
        _ => 0,
    });
    assert_eq!(repositories, 1);
    save(&source, &mut cx);
    assert_eq!(depth(&workspace, &cx), 1);
    assert_eq!(
        event.read_with(&cx, |e, _| e.source.clone().map(|s| s.1)),
        Some("Synthetic register".to_owned())
    );
    save(&event, &mut cx);
    assert_eq!(depth(&workspace, &cx), 0);

    let (event_handle, place_handle) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&home).unwrap();
        let handle = person
            .get_event_ref_list()
            .last()
            .unwrap()
            .r#ref
            .clone()
            .unwrap();
        let event = db.get_event_from_handle(&handle).unwrap();
        let place = db.get_place_from_handle(event.get_place_handle()).unwrap();
        assert_eq!(
            place.get_placeref_list()[0].r#ref.as_ref(),
            Some(&enclosing)
        );
        let citation = db
            .get_citation_from_handle(&event.get_citation_list()[0])
            .unwrap();
        let source = db
            .get_source_from_handle(citation.get_reference_handle().unwrap())
            .unwrap();
        assert_eq!(source.get_title(), "Synthetic register");
        let repository = db
            .get_repository_from_handle(source.get_reporef_list()[0].r#ref.as_ref().unwrap())
            .unwrap();
        assert_eq!(repository.get_name(), "Synthetic archive");
        (handle, event.get_place_handle().clone())
    });
    assert_eq!(place_handle, new_place.0);

    // The event's citation, edited from D7.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(
            EventTarget::Person(home.clone()),
            Some(event_handle.clone()),
            window,
            cx,
        )
    });
    let event = event_editor(&workspace, &cx);
    let citation = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .get_event_from_handle(&event_handle)
            .unwrap()
            .get_citation_list()[0]
            .clone()
    });
    event.update(&mut cx, |_, cx| {
        cx.emit(EventRequest::Citation(citation.clone()))
    });
    cx.run_until_parked();
    let editor = record_editor(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("page", "folio 12", window, cx);
        e.confidence = saga_model::citation::Citation::CONF_HIGH;
    });
    save(&editor, &mut cx);
    assert_eq!(depth(&workspace, &cx), 1);
    workspace.read_with(&cx, |ws, _| {
        let c = ws
            .tree()
            .unwrap()
            .db
            .get_citation_from_handle(&citation)
            .unwrap();
        assert_eq!(c.get_page(), "folio 12");
        assert_eq!(
            c.get_confidence_level(),
            saga_model::citation::Citation::CONF_HIGH
        );
        assert_eq!(
            ws.undo_labels().0.as_deref(),
            Some("Undo Edit Citation (folio 12)")
        );
    });
    event.update(&mut cx, |_, cx| cx.emit(EditorEvent::Cancel));
    cx.run_until_parked();

    // A note of a person, edited from the person editor.
    let (person, note) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let p = db
            .iter_people()
            .filter_map(Result::ok)
            .find(|p| !p.note_list().is_empty())
            .unwrap();
        (p.handle.clone().unwrap(), p.note_list()[0].clone())
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(person.clone()), window, cx)
    });
    let editor = person_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| cx.emit(OpenNote(note.clone())));
    cx.run_until_parked();
    let note_editor = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Note(e)) => e.clone(),
        _ => panic!("no note editor"),
    });
    note_editor.update_in(&mut cx, |e, window, cx| {
        e.set_text("A rewritten synthetic note.", window, cx)
    });
    save(&note_editor, &mut cx);
    assert_eq!(depth(&workspace, &cx), 1);
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(
            ws.tree()
                .unwrap()
                .db
                .get_note_from_handle(&note)
                .unwrap()
                .get(),
            "A rewritten synthetic note."
        );
    });
}

/// Deleting an event (Gramps' two questions), deleting a family, and the Reorder Relationships dialog.
#[gpui::test]
async fn delete_and_reorder(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-delete").await;
    let (event, events) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&home).unwrap();
        (
            person.get_event_ref_list()[0].r#ref.clone().unwrap(),
            db.get_number_of_events(),
        )
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(
            EventTarget::Person(home.clone()),
            Some(event.clone()),
            window,
            cx,
        )
    });
    let editor = event_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EventRequest::Delete(event.clone()))
    });
    cx.run_until_parked();
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert!(cx.has_pending_prompt(), "the in-use question follows");
    cx.simulate_prompt_answer("Yes");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(
            ws.editor_depth(),
            0,
            "the editor of the deleted event closed"
        );
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_events(), events - 1);
        let person = db.get_person_from_handle(&home).unwrap();
        assert!(
            !person
                .get_event_ref_list()
                .iter()
                .any(|r| r.r#ref.as_ref() == Some(&event))
        );
        assert!(
            ws.undo_labels()
                .0
                .unwrap()
                .starts_with("Undo Delete Event [")
        );
    });

    // A family deleted: its people no longer refer to it.
    let (family, families) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        (
            db.iter_families().next().unwrap().unwrap(),
            db.get_number_of_families(),
        )
    });
    let handle = family.handle.clone().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.delete_family(&handle, window, cx)
    });
    cx.run_until_parked();
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_families(), families - 1);
        let father = db
            .get_person_from_handle(family.get_father_handle().unwrap())
            .unwrap();
        assert!(!father.get_family_handle_list().contains(&handle));
        assert_eq!(ws.undo_labels().0.as_deref(), Some("Undo Remove Family"));
    });

    // Reorder the families of a person who has two or more.
    let person = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_people()
            .filter_map(Result::ok)
            .find(|p| p.get_family_handle_list().len() >= 2)
            .unwrap()
    });
    let handle = person.handle.clone().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.reorder(&handle, window, cx));
    let editor = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Reorder(e)) => e.clone(),
        _ => panic!("no reorder dialog"),
    });
    editor.update(&mut cx, |e, cx| {
        e.select(List::Families, 0, cx);
        e.shift(List::Families, false, cx);
    });
    assert_eq!(editor.read_with(&cx, |e, _| e.selected.1), Some(1));
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.editor_depth(), 0);
        let db = &ws.tree().unwrap().db;
        let now = db.get_person_from_handle(&handle).unwrap();
        let before = person.get_family_handle_list();
        assert_eq!(now.get_family_handle_list()[0], before[1]);
        assert_eq!(now.get_family_handle_list()[1], before[0]);
        assert!(
            ws.undo_labels()
                .0
                .unwrap()
                .starts_with("Undo Reorder Relationships: ")
        );
    });
}
