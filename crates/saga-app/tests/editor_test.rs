//! The editors in the main window, headless (`saga_app::records::editor`): the D7 event editor and the date field, on example.gramps.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::family::family_editor::{FamilyEditor, Slot, UNION};
use saga_app::family::reorder_editor::List;
use saga_app::person::person_editor::PersonEditor;
use saga_app::records::editor::event_editor::{EventEditor, EventRequest};
use saga_app::records::editor::frame::EditorEvent;
use saga_app::records::event_block::{EventPage, OpenNote, Presence};
use saga_app::records::form_page::FormPage;
use saga_app::records::record_editor::{NewRepository, RecordEditor};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_app::shell::section::Section;
use saga_app::ui::datefield::{self, Qualifier};
use saga_date::date::{Modifier, Quality};
use saga_db::dbconst::ObjKey;
use saga_model::citationbase::CitationBase;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::placebase::PlaceBase;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit::EventTarget;
use saga_usecases::event_form::Who;
use saga_usecases::family_form::UnionKind;

/// The preference "interface.dont-ask" is of the whole process: the test that changes it and those that wait for a question on leaving take turns.
static DONT_ASK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

/// A link typed in the source field becomes a source when the field is left. The click that leaves the field still does what its button says, although the line is then drawn anew: GPUI counts a click only when the button is still under the mouse at the release.
#[gpui::test]
async fn a_click_that_leaves_a_link_is_not_lost(cx: &mut TestAppContext) {
    use saga_app::person::person_editor::BIRTH;
    const LINK: &str = "https://archives.aisne.fr/ark:/63271/vta5241/daogrp/0/45";
    const OTHER: &str = "https://archives.aisne.fr/ark:/63271/vta5241/daogrp/0/46";
    let (workspace, mut cx, _dir, _) = open(cx, "editor-link-click").await;
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(1400.)));
    cx.update(|window, _| window.activate_window());
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(OTHER.to_owned()));

    // The button pressed, then the sources the block has, whether files are asked for, and whether the people present are asked for.
    for (button, sources, files, people) in [
        ("person-birth-image", 1, true, false),
        ("person-birth-paste", 2, false, false),
        ("person-birth-people", 1, false, true),
    ] {
        workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
        let editor = person_editor(&workspace, &cx);
        editor.update_in(&mut cx, |e, window, cx| {
            e.set_block_field(BIRTH, "source", LINK, window, cx);
            let field = e.blocks[BIRTH].source.clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        });
        cx.run_until_parked();
        let at = cx
            .debug_bounds(button)
            .unwrap_or_else(|| panic!("{button} is shown"))
            .center();
        // The window is drawn between the press and the release, as it is under a real finger.
        cx.simulate_mouse_down(at, gpui::MouseButton::Left, Default::default());
        cx.run_until_parked();
        cx.simulate_mouse_up(at, gpui::MouseButton::Left, Default::default());
        cx.run_until_parked();

        assert_eq!(cx.did_prompt_for_paths(), files, "{button}");
        editor.read_with(&cx, |e, _| {
            assert_eq!(e.blocks[BIRTH].new_sources.len(), sources, "{button}");
            assert_eq!(e.blocks[BIRTH].show_people, people, "{button}");
        });
        if files {
            cx.simulate_path_prompt_response(|_| None);
        }
        editor.update(&mut cx, |_, cx| cx.emit(EditorEvent::Cancel));
        cx.run_until_parked();
    }

    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let editor = person_editor(&workspace, &cx);
    let type_link = |cx: &mut VisualTestContext| {
        editor.update_in(cx, |e, window, cx| {
            e.blocks[BIRTH].new_sources.clear();
            e.set_block_field(BIRTH, "source", LINK, window, cx);
            let field = e.blocks[BIRTH].source.clone();
            field.update(cx, |field, cx| field.focus(window, cx));
        });
        cx.run_until_parked();
    };
    let sources =
        |cx: &VisualTestContext| editor.read_with(cx, |e, _| e.blocks[BIRTH].new_sources.len());

    // A click quicker than the drawing of the window keeps the link typed, beside the one pasted.
    type_link(&mut cx);
    let paste = cx.debug_bounds("person-birth-paste").unwrap().center();
    editor.update_in(&mut cx, |e, window, cx| e.paste_source(BIRTH, window, cx));
    cx.run_until_parked();
    assert_eq!(sources(&cx), 2);

    // The link typed is the one of the clipboard: it is one source, not two.
    type_link(&mut cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!("{LINK}\n")));
    editor.update_in(&mut cx, |e, window, cx| e.paste_source(BIRTH, window, cx));
    cx.run_until_parked();
    assert_eq!(sources(&cx), 1);

    // A text that is not a link goes in the field, which stays in sight beside the link kept.
    type_link(&mut cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
        "Parish register".to_owned(),
    ));
    editor.update_in(&mut cx, |e, window, cx| e.paste_source(BIRTH, window, cx));
    cx.run_until_parked();
    assert_eq!(sources(&cx), 1);
    editor.read_with(&cx, |e, cx| {
        assert_eq!(e.blocks[BIRTH].source.read(cx).value(), "Parish register");
    });
    assert!(
        cx.debug_bounds("person-birth-paste").is_some(),
        "the field is shown"
    );

    // A second button pressed before the release does not leave the link in the field.
    type_link(&mut cx);
    for button in [gpui::MouseButton::Left, gpui::MouseButton::Right] {
        cx.simulate_mouse_down(paste, button, Default::default());
        cx.run_until_parked();
    }
    assert_eq!(sources(&cx), 0, "nothing moves while the mouse is pressed");
    cx.simulate_mouse_up(
        gpui::point(gpui::px(2.), gpui::px(2.)),
        gpui::MouseButton::Left,
        Default::default(),
    );
    cx.run_until_parked();
    assert_eq!(sources(&cx), 1);

    // Without the mouse, the link becomes a source as soon as the field is left.
    type_link(&mut cx);
    cx.update(|window, cx| window.blur(cx));
    cx.run_until_parked();
    assert_eq!(sources(&cx), 1);
}

/// The page "Edit" sets the type and the date of the person's own name; a page saved without touching them leaves the name as it was.
#[gpui::test]
async fn the_type_and_date_of_the_main_name(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-main-name").await;
    let name = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_person_from_handle(&home).unwrap().primary_name
        })
    };
    let before = name(&cx);
    // "The day after the storm" is a date that Saga keeps without understanding it.
    for (kind, custom, date, year) in [
        (None, None, None, before.date.get_year()),
        (Some(3), None, Some("about 1870"), 1870),
        (None, Some("Stage name"), None, 1870),
        (None, None, Some("the day after the storm"), 0),
        (None, None, None, 0),
        (None, None, Some(""), 0),
    ] {
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.edit_person(Some(home.clone()), window, cx)
        });
        let editor = person_editor(&workspace, &cx);
        let held = name(&cx);
        editor.update_in(&mut cx, |e, window, cx| {
            if let Some(kind) = kind {
                e.set_name_kind(Some(kind), cx);
            }
            if let Some(custom) = custom {
                e.set_name_kind(None, cx);
                e.set_field("name-kind", custom, window, cx);
            }
            if let Some(date) = date {
                let field = e.name_date().clone();
                field.update(cx, |field, cx| field.set_text(date, window, cx));
            }
        });
        editor.update(&mut cx, |_, cx| {
            cx.emit(EditorEvent::Save { another: false })
        });
        cx.run_until_parked();
        let after = name(&cx);
        assert_eq!(after.date.get_year(), year);
        match (kind, custom) {
            (Some(kind), _) => assert_eq!(after.get_type().value(), kind),
            (_, Some(custom)) => assert_eq!(after.get_type().to_string(), custom),
            _ => assert_eq!(after.get_type(), held.get_type()),
        }
        match date {
            None => assert_eq!(after.date, held.date),
            Some("") => assert!(after.date.is_empty()),
            Some(_) if year == 0 => assert_eq!(after.date.get_text(), date.unwrap()),
            Some(_) => {}
        }
        assert_eq!(after.get_first_name(), before.get_first_name());
    }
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
        (place.handle.unwrap(), source)
    });
    // The title of a source of the tree, typed in the block the page has too.
    let (source, title) = (
        source.handle.clone().unwrap(),
        source.get_title().to_owned(),
    );
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_type(EventType::BURIAL, cx);
        e.set_date_text("12 June 1901", window, cx);
        e.set_place(Some((place.clone(), "a place".into())), cx);
        e.set_block_field(0, "source", &title, window, cx);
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
            .saga_id
            .unwrap()
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_type(EventType::DEATH, cx);
        e.set_saga_id(&used, window, cx);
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

/// Another tree in place of the open one, as a double-click asks for it: what was typed and not saved is lost only after a question.
#[gpui::test]
async fn opening_another_tree_asks_before_losing_input(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (workspace, mut cx, dir, home) = open(cx, "editor-replace").await;
    let _turn = DONT_ASK.lock().unwrap_or_else(|e| e.into_inner());
    let first = workspace.read_with(&cx, |ws, _| ws.tree().unwrap().path.clone());
    let second = dir.file("second.saga");
    std::fs::copy(&first, &second).unwrap();
    let path =
        |cx: &VisualTestContext| workspace.read_with(cx, |ws, _| ws.tree().unwrap().path.clone());
    let ask = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.open_path(second.clone(), false, window, cx)
        });
        cx.run_until_parked();
    };

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(home), window, cx)
    });
    person_editor(&workspace, &cx).update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Typed", window, cx)
    });
    ask(&mut cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert_eq!(path(&cx), first);
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 1);

    // A draft counts too.
    workspace.update(&mut cx, |ws, cx| ws.close_editor(true, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.draft_count()), 1);
    ask(&mut cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Open without saving");
    for _ in 0..1000 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(20));
        cx.run_until_parked();
        if path(&cx) == second {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("the second tree is not open");
}

/// A click on an element of the page, by its debug selector.
fn click(selector: &'static str, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

/// A new person on the page: their birth with a place of the tree chosen in the search, the link of the record and a witness, their death at a new place, a note, an attribute, private. One Undo takes everything back.
#[gpui::test]
async fn new_person_on_the_page(cx: &mut TestAppContext) {
    use saga_app::person::person_editor::{
        BIRTH, DEATH, SECTION_ATTRIBUTES, SECTION_NOTES, section_of,
    };
    use saga_model::attrbase::AttributeRootBase;
    use saga_model::attribute::AttributeRoot;
    use saga_model::datebase::DateBase;
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-person-page").await;
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(950.)));
    let counts = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            [
                db.get_number_of_people(),
                db.get_number_of_events(),
                db.get_number_of_places(),
                db.get_number_of_citations(),
                db.get_number_of_notes(),
            ]
        })
    };
    let before = counts(&cx);
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let editor = person_editor(&workspace, &cx);
    assert!(!editor.read_with(&cx, |e, cx| e.is_changed(cx)));
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Lewis", window, cx);
        e.set_field("surname", "Testman", window, cx);
        e.set_gender(Person::MALE, cx);
        e.set_date(BIRTH, "about 1850", window, cx);
        e.set_block_field(BIRTH, "place", "Gainesville", window, cx);
        e.set_new_note("A synthetic note.", window, cx);
        e.go_to(section_of(BIRTH), cx);
    });
    click("person-birth-place-0", &mut cx);
    cx.write_to_clipboard(gpui::ClipboardItem::new_string(
        " https://archives.aisne.fr/ark:/63271/vta5241/daogrp/0/45 ".to_owned(),
    ));
    editor.update_in(&mut cx, |e, window, cx| {
        e.paste_source(BIRTH, window, cx);
        e.set_block_field(BIRTH, "who", "Ada Synthetic", window, cx);
        e.go_to(section_of(BIRTH), cx);
    });
    // A name typed and not chosen is not lost: the save says so.
    save(&editor, &mut cx);
    assert!(editor.read_with(&cx, |e, _| e.error().is_some()));
    click("person-birth-who-new", &mut cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_date(DEATH, "12 March 1921", window, cx);
        e.set_block_field(DEATH, "place", "Nowhere Synthetic", window, cx);
    });
    editor.read_with(&cx, |e, cx| {
        assert!(e.is_changed(cx));
        assert_eq!(e.blocks[BIRTH].new_sources.len(), 1);
        assert_eq!(e.blocks[BIRTH].added.len(), 1);
        assert!(e.blocks[BIRTH].chosen.is_some());
    });
    click("person-contents-6", &mut cx);
    assert_eq!((SECTION_NOTES, SECTION_ATTRIBUTES), (5, 6));
    click("person-attribute-new", &mut cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_attribute(0, "Eye colour", "green", window, cx)
    });
    click("person-private", &mut cx);
    assert!(editor.read_with(&cx, |e, _| e.private));
    click("editor-save", &mut cx);

    assert_eq!(
        counts(&cx),
        [
            before[0] + 2,
            before[1] + 2,
            before[2] + 1,
            before[3] + 1,
            before[4] + 2
        ]
    );
    let lewis = workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(ws.selected().unwrap()).unwrap();
        assert!(person.private);
        let attribute = &person.get_attribute_list()[0];
        assert_eq!(attribute.get_type().to_string(), "Eye colour");
        assert_eq!(attribute.get_value(), "green");
        let event = |r: Option<&saga_model::eventref::EventRef>| {
            db.get_event_from_handle(r.unwrap().r#ref.as_ref().unwrap())
                .unwrap()
        };
        let birth = event(person.get_birth_ref());
        assert_eq!(birth.get_date_object().get_year(), 1850);
        assert_eq!(birth.get_citation_list().len(), 1);
        let place = db.get_place_from_handle(birth.get_place_handle()).unwrap();
        assert!(place.get_name().get_value().contains("Gainesville"));
        let death = event(person.get_death_ref());
        assert_eq!(death.get_date_object().get_year(), 1921);
        let place = db.get_place_from_handle(death.get_place_handle()).unwrap();
        assert_eq!(place.get_name().get_value(), "Nowhere Synthetic");
        person
    });

    // The same person again: what was saved shows; saying that no death is known deletes it.
    let handle = lewis.handle.clone().unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(handle.clone()), window, cx)
    });
    let editor = person_editor(&workspace, &cx);
    editor.read_with(&cx, |e, _| {
        assert_eq!(e.blocks[BIRTH].participants[0].name, "Synthetic, Ada");
        assert_eq!(e.blocks[BIRTH].citations.len(), 1);
        assert!(e.blocks[DEATH].open);
    });
    click("person-contents-3", &mut cx);
    click("death-state-2", &mut cx);
    save(&editor, &mut cx);
    assert_eq!(counts(&cx)[1], before[1] + 1);

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.undo(window, cx);
        ws.undo(window, cx);
    });
    assert_eq!(counts(&cx), before);
}

/// "Take off" beside an occupation, another name and a note, "Delete" on an event: what is new goes at once, a known event waits for the save, with what its event holds.
#[gpui::test]
async fn take_off_on_the_page(cx: &mut TestAppContext) {
    use saga_app::person::person_editor::{BIRTH, DEATH};
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-take-off").await;
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(950.)));
    let events = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_events())
    };
    let before = events(&cx);
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let editor = person_editor(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Lewis", window, cx);
        e.set_field("surname", "Testman", window, cx);
        e.set_gender(Person::MALE, cx);
        e.set_field("occupation", "Synthetic farmer", window, cx);
        e.add_occupation(window, cx);
        e.set_new_note("A synthetic note.", window, cx);
        e.set_date(BIRTH, "1850", window, cx);
        assert!(!e.can_delete(BIRTH), "nothing to delete yet");
    });
    click("person-occupation-off-1", &mut cx);
    click("person-more-names", &mut cx);
    click("person-name-new", &mut cx);
    click("person-name-new", &mut cx);
    click("person-name-off-1", &mut cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_name(0, "Louis", "Testman", window, cx)
    });
    save(&editor, &mut cx);
    assert_eq!(events(&cx), before + 2);
    let read = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_person_from_handle(ws.selected().unwrap()).unwrap()
        })
    };
    let lewis = read(&cx);
    assert_eq!(lewis.alternate_names.len(), 1);
    assert_eq!(lewis.get_note_list().len(), 1);

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(lewis.handle.clone(), window, cx)
    });
    let editor = person_editor(&workspace, &cx);
    click("person-occupation-off-0", &mut cx);
    assert!(editor.read_with(&cx, |e, cx| e.is_changed(cx)));
    click("person-occupation-keep-0", &mut cx);
    assert!(!editor.read_with(&cx, |e, cx| e.is_changed(cx)));
    click("person-occupation-off-0", &mut cx);
    click("person-name-off-0", &mut cx);
    click("person-birth-delete", &mut cx);
    assert!(!editor.read_with(&cx, |e, _| e.can_delete(DEATH)));
    click("person-contents-5", &mut cx);
    click("person-note-0-off", &mut cx);
    save(&editor, &mut cx);
    let lewis = read(&cx);
    assert_eq!(events(&cx), before);
    assert!(lewis.get_event_ref_list().is_empty());
    assert!(lewis.alternate_names.is_empty());
    assert!(lewis.get_note_list().is_empty());
}

/// The page takes the place of the sheet: going elsewhere keeps it as a draft, which comes back; the pencil of a birth opens it on that part, and the one of another event opens the event editor.
#[gpui::test]
async fn the_page_and_the_sheet(cx: &mut TestAppContext) {
    use saga_app::person::person_editor::{BAPTISM, BIRTH, block_of};
    use saga_app::shell::section::Section;
    let (workspace, mut cx, _dir, home) = open(cx, "editor-page-sheet").await;
    let (birth, other) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_handle(&home).unwrap();
        let events: Vec<String> = person
            .get_event_ref_list()
            .iter()
            .filter_map(|r| r.r#ref.clone())
            .collect();
        (
            person.get_birth_ref().unwrap().r#ref.clone().unwrap(),
            events
                .into_iter()
                .find(|e| block_of(db, &person, e).is_none()),
        )
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event_of(&home, Some(birth), window, cx)
    });
    let editor = person_editor(&workspace, &cx);
    assert!(editor.read_with(&cx, |e, cx| e.blocks[BIRTH].open && !e.is_changed(cx)));
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_date(BAPTISM, "1 May 1900", window, cx)
    });

    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("collaboration-toast").is_some(),
        "a message says that it is not saved"
    );
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        assert_eq!(ws.section(), Section::Tree);
        assert_eq!(ws.draft_count(), 1);
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(home.clone()), window, cx)
    });
    assert_eq!(person_editor(&workspace, &cx), editor);
    assert!(editor.read_with(&cx, |e, cx| e.is_changed(cx)));

    // Escape asks before it leaves the changes.
    cx.run_until_parked();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.simulate_prompt_answer("Close without saving");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        assert_eq!(ws.draft_count(), 0);
    });

    if let Some(other) = other {
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.edit_event_of(&home, Some(other), window, cx)
        });
        event_editor(&workspace, &cx);
    }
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

/// "Add the father" of the tree's menu: the page of the union with that of the new person over it, the guessed surname, the new father back in the family, one new family; then a family's children reordered and an event added, saved together.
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

    // Another marriage is written on the page itself.
    family.update_in(&mut cx, |e, window, cx| {
        e.add_event(EventType::from_value(EventType::MARRIAGE), window, cx);
        let added = e.blocks.len() - 1;
        e.set_date(added, "1901", window, cx);
    });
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

/// Adding the parents of someone: the father made on his own page, over the union and back to it with what was typed; the type of the union in its list, its date, a separation; one save, one Undo.
#[gpui::test]
async fn parents_on_the_page(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-union").await;
    let counts = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            [db.get_number_of_families(), db.get_number_of_events()]
        })
    };
    let (orphan, other) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let mut alone = db.iter_people().filter_map(Result::ok).filter(|p| {
            p.get_parent_family_handle_list().is_empty() && p.get_family_handle_list().is_empty()
        });
        let mut next = || alone.next().unwrap().handle.unwrap();
        (next(), next())
    });
    let before = counts(&cx);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_parents(&orphan, window, cx);
    });
    cx.run_until_parked();
    if cx.has_pending_prompt() {
        cx.simulate_prompt_answer("Close");
        cx.run_until_parked();
    }
    let family = family_editor(&workspace, &cx);
    family.read_with(&cx, |e, cx| {
        assert!(
            e.title().starts_with("Add the parents of "),
            "{}",
            e.title()
        );
        assert!(!e.is_changed(cx));
        assert!(!e.adds_another());
        assert!(e.blocks[UNION].open, "the union is open from the start");
        assert_eq!(
            e.union_kind(),
            UnionKind::Unknown,
            "not a marriage by default"
        );
    });

    // What is typed stays while the father is made on his page.
    click("family-union-type", &mut cx);
    click("family-union-type-1", &mut cx);
    family.update_in(&mut cx, |e, window, cx| {
        e.set_date(UNION, "10 April 1920", window, cx)
    });
    click("family-father-new", &mut cx);
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 2);
    let father = person_editor(&workspace, &cx);
    assert!(
        cx.debug_bounds("person-back").is_some(),
        "the whole page of a person, not a window"
    );
    father.update_in(&mut cx, |e, window, cx| {
        assert!(!e.adds_another());
        e.set_field("given", "Paul", window, cx);
        e.set_field("surname", "Synthetic", window, cx);
    });
    // Another section, then the parents again: both pages come back.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 0);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.add_parent(&orphan, Slot::Father, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(person_editor(&workspace, &cx), father);
    save(&father, &mut cx);
    assert_eq!(family_editor(&workspace, &cx), family);
    family.read_with(&cx, |e, cx| {
        let (handle, _) = e.father.as_ref().expect("the new father");
        assert_eq!(e.member(handle).unwrap().given, "Paul");
        assert_eq!(e.union_kind(), UnionKind::Unmarried);
        assert!(e.is_changed(cx));
    });

    // A name typed and not chosen holds the save back; the mother is chosen in the list.
    let name = workspace.read_with(&cx, |ws, _| {
        saga_app::family::family_editor::person_label(&ws.tree().unwrap().db, &other)
    });
    let id = name
        .rsplit('(')
        .next()
        .unwrap()
        .trim_end_matches(')')
        .to_owned();
    family.update_in(&mut cx, |e, window, cx| {
        e.search(Slot::Mother, &id, window, cx)
    });
    save(&family, &mut cx);
    assert!(family.read_with(&cx, |e, _| e.error().is_some()));
    click("family-mother-0", &mut cx);
    assert_eq!(
        family.read_with(&cx, |e, _| e.mother.clone().unwrap().0),
        other
    );

    // A separation, one event more; an event added by mistake goes at once.
    family.update(&mut cx, |e, cx| e.go_to(2, cx));
    click("family-event-add", &mut cx);
    click("family-event-add-7", &mut cx);
    family.update_in(&mut cx, |e, window, cx| {
        assert_eq!(e.blocks[1].title(), "Separation");
        e.set_date(1, "1930", window, cx);
        e.add_event(EventType::from_value(EventType::DIVORCE), window, cx);
        e.delete_block(2, cx);
        assert_eq!(e.blocks.len(), 2);
    });
    let before = [before[0], counts(&cx)[1]];
    save(&family, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.editor_depth(), 0);
        let db = &ws.tree().unwrap().db;
        let child = db.get_person_from_handle(&orphan).unwrap();
        let handle = &child.get_parent_family_handle_list()[0];
        let saved = db.get_family_from_handle(handle).unwrap();
        assert_eq!(saved.get_mother_handle(), Some(&other));
        assert_eq!(saved.get_relationship().value(), FamilyRelType::UNMARRIED);
        let events = saga_usecases::family_form::events_of(db, &saved);
        let types: Vec<String> = events.iter().map(|e| e.get_type().to_string()).collect();
        assert_eq!(types, ["Union", "Separation"]);
        assert_eq!(ws.undo_labels().0.as_deref(), Some("Undo Add Family"));
    });
    assert_eq!(counts(&cx), [before[0] + 1, before[1] + 2]);
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(counts(&cx), before);
}

/// A union of the tree: nothing changes until something is typed; an event deleted waits for the save and can be kept; what the page does not show stays.
#[gpui::test]
async fn a_union_of_the_tree(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, _home) = open(cx, "editor-union-tree").await;
    let base = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_families()
            .filter_map(Result::ok)
            .find(|f| {
                !f.get_event_ref_list().is_empty()
                    && f.get_father_handle().is_some()
                    && f.get_mother_handle().is_some()
            })
            .expect("a couple with an event")
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_family(base.handle.clone(), window, cx)
    });
    let family = family_editor(&workspace, &cx);
    family.update_in(&mut cx, |e, window, cx| {
        e.add_event(EventType::from_value(EventType::DIVORCE), window, cx)
    });
    save(&family, &mut cx);
    let read = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_family_from_handle(base.handle.as_ref().unwrap())
                .unwrap()
        })
    };
    let edit = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.edit_family(base.handle.clone(), window, cx)
        });
        cx.run_until_parked();
        family_editor(&workspace, cx)
    };
    let base = read(&cx);
    let family = edit(&mut cx);
    family.read_with(&cx, |e, cx| {
        assert!(!e.is_changed(cx));
        assert_eq!(e.blocks.len(), base.get_event_ref_list().len());
    });
    save(&family, &mut cx);
    assert_eq!(read(&cx), base, "saved as it is");

    let family = edit(&mut cx);
    family.update(&mut cx, |e, cx| {
        e.delete_block(1, cx);
        assert!(e.is_changed(cx));
        e.blocks[1].remove = false;
        assert!(!e.is_changed(cx), "kept");
        e.delete_block(1, cx);
    });
    save(&family, &mut cx);
    let now = read(&cx);
    assert_eq!(
        now.get_event_ref_list().len(),
        base.get_event_ref_list().len() - 1
    );
    assert_eq!(now.attribute_list, base.attribute_list);
    assert_eq!(now.citation_list, base.citation_list);
    assert_eq!(now.media_list, base.media_list);
    assert_eq!(now.saga_id, base.saga_id);
}

/// A father added to a union that has none, from the family view: the link back asks before it leaves what is not saved; once saved, the family view and the sheet of a child show him at once.
#[gpui::test]
async fn a_father_added_to_a_union(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-union-father").await;
    let (union, father, child) = workspace.update(&mut cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let union = db
            .iter_families()
            .filter_map(Result::ok)
            .find(|f| {
                f.get_father_handle().is_some_and(|h| *h != home)
                    && f.get_mother_handle().is_some()
                    && !f.get_child_ref_list().is_empty()
            })
            .expect("a couple with a child");
        let father = union.get_father_handle().cloned().unwrap();
        let child = union.get_child_ref_list()[0].r#ref.clone().unwrap();
        (union.handle.unwrap(), father, child)
    });
    let edit = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.edit_family(Some(union.clone()), window, cx)
        });
        cx.run_until_parked();
        family_editor(&workspace, cx)
    };
    let set_father = |father: Option<&String>, cx: &mut VisualTestContext| {
        let family = edit(cx);
        let person = father.map(|h| (h.clone(), "the father".to_owned()));
        family.update(cx, |e, cx| e.set_person(Slot::Father, person, cx));
        cx.run_until_parked();
    };
    let shown = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let family = ws.family().expect("the family view");
            family.father.as_ref().map(|p| p.card.handle.clone())
        })
    };
    workspace.update(&mut cx, |ws, cx| {
        ws.select(&child, cx);
        ws.show_family(&union, cx);
    });
    set_father(None, &mut cx);
    save(&family_editor(&workspace, &cx), &mut cx);
    assert_eq!(shown(&cx), None);

    // Nothing typed: the link back asks nothing and keeps nothing.
    edit(&mut cx);
    click("family-back", &mut cx);
    assert!(!cx.has_pending_prompt());
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        assert_eq!(ws.draft_count(), 0);
    });

    // The father chosen, then the link back: Cancel stays on the page, Save writes him.
    set_father(Some(&father), &mut cx);
    click("family-back", &mut cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_some()));
    click("family-back", &mut cx);
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_none()));
    assert_eq!(shown(&cx), Some(father.clone()));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Person, cx));
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.selected(), Some(child.as_str()));
        let sheet = ws.sheet().expect("the sheet of the child");
        assert!(
            sheet
                .parents
                .iter()
                .any(|parents| { parents.father.as_ref().map(|p| &p.handle) == Some(&father) })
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

/// From D7: a new place under another, then the block of the page (a new source, a witness, a note, taken back by one Undo), a new repository from the source, then the citation of the event edited; from the person editor, a note edited.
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

    // The block of the page, in the window: a new source by its title, a witness of the tree and a note.
    let (witness, events_before) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let witness = db
            .iter_people()
            .filter_map(Result::ok)
            .find(|p| p.handle.as_ref() != Some(&home))
            .unwrap();
        (witness.handle.unwrap(), db.get_number_of_events())
    });
    assert!(cx.debug_bounds("event-sources").is_some());
    assert!(cx.debug_bounds("event-more").is_some());
    event.update_in(&mut cx, |e, window, cx| {
        e.set_block_field(0, "source", "Synthetic register", window, cx);
        e.add_presence(
            0,
            Who::Tree(witness.clone()),
            "A witness".into(),
            window,
            cx,
        );
        e.add_block_note(0, window, cx);
        e.blocks[0].notes[0]
            .text
            .update(cx, |s, cx| s.set_value("A synthetic note.", window, cx));
    });
    save(&event, &mut cx);
    assert_eq!(depth(&workspace, &cx), 0);
    let source = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_events(), events_before + 1);
        let person = db.get_person_from_handle(&home).unwrap();
        let handle = person.get_event_ref_list().last().unwrap().r#ref.clone();
        let event = db.get_event_from_handle(&handle.clone().unwrap()).unwrap();
        assert_eq!(event.note_list().len(), 1);
        assert_eq!(
            db.get_note_from_handle(&event.note_list()[0])
                .unwrap()
                .get(),
            "A synthetic note."
        );
        let present = db.get_person_from_handle(&witness).unwrap();
        let reference = present
            .get_event_ref_list()
            .iter()
            .find(|r| r.r#ref == handle)
            .expect("the witness has the event");
        assert_eq!(
            reference.role.value(),
            saga_model::eventroletype::EventRoleType::WITNESS
        );
        let citation = db
            .get_citation_from_handle(&event.get_citation_list()[0])
            .unwrap();
        citation.get_reference_handle().unwrap().clone()
    });

    // One Undo takes back the event with its source, its note and its witness; Redo brings them again.
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_eq!(db.get_number_of_events(), events_before);
        assert!(db.get_source_from_handle(&source).is_err());
    });
    workspace.update_in(&mut cx, |ws, window, cx| ws.redo(window, cx));
    cx.run_until_parked();

    // The new source, from the list of sources, with a new repository.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Source, &source, window, cx)
    });
    cx.run_until_parked();
    let editor = record_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| cx.emit(NewRepository));
    cx.run_until_parked();
    assert_eq!(depth(&workspace, &cx), 2);
    let repository = record_editor(&workspace, &cx);
    repository.update_in(&mut cx, |e, window, cx| {
        e.set_field("name", "Synthetic archive", window, cx)
    });
    save(&repository, &mut cx);
    assert_eq!(depth(&workspace, &cx), 1);
    save(&editor, &mut cx);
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
    cx.run_until_parked();
    assert!(cx.debug_bounds("event-source-edit-0").is_some());
    click("event-source-edit-0", &mut cx);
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
    assert!(!cx.has_pending_prompt(), "one question, not two");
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

/// The kinds of the date field: each gives its modifier and quality, and a date gives its kind back; "Or" and "Between" are both a range.
#[test]
fn date_field_kinds() {
    use saga_app::ui::date_input::{Fields, Kind};
    use saga_date::date::{Calendar, Date, Dmy};
    let mut fields = Fields::of(&Date::new());
    assert!(fields.is_empty());
    assert!(fields.build().unwrap().is_empty());
    fields.start = Dmy::new(28, 1, 1755, false);
    for kind in Kind::OFFERED {
        let mut f = fields.with_kind(kind);
        f.stop = Dmy::new(0, 0, 1760, false);
        let date = f.build().unwrap();
        assert_eq!(date.get_modifier(), kind.modifier(), "{kind:?}");
        assert_eq!(date.get_quality(), kind.quality(), "{kind:?}");
        let back = if kind == Kind::Or {
            Kind::Between
        } else {
            kind
        };
        assert_eq!(Kind::of(&date), back);
        assert_eq!(date.is_compound(), kind.compound());
    }
    // A date that does not exist is refused.
    fields.start = Dmy::new(31, 2, 1755, false);
    assert!(fields.build().is_err());
    // The calendar converts the date: 22 September 1792 is 1 vendémiaire of year 1.
    fields.start = Dmy::new(22, 9, 1792, false);
    let french = fields.with_calendar(Calendar::French);
    assert_eq!(french.calendar, Calendar::French);
    assert_eq!(french.start, Dmy::new(1, 1, 1, false));
    assert_eq!(
        french.with_calendar(Calendar::Gregorian).start,
        fields.start
    );
    assert_eq!(
        saga_app::ui::date_input::month_names(Calendar::French).len(),
        14
    );
}

/// The date field of the event editor: the kind menu gives a range with its second date, the month menu chooses the month, the preview shows the date.
#[gpui::test]
async fn date_field_menus(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-date-field").await;
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    cx.run_until_parked();
    let editor = event_editor(&workspace, &cx);
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        let point = cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id}"))
            .center();
        cx.simulate_click(point, gpui::Modifiers::none());
        cx.run_until_parked();
    };
    editor.update_in(&mut cx, |e, window, cx| e.set_date_text("1755", window, cx));
    cx.run_until_parked();
    click(&mut cx, "date-kind");
    click(&mut cx, "date-kind-6");
    assert!(cx.debug_bounds("date-stop-month").is_some());
    click(&mut cx, "date-start-month");
    click(&mut cx, "date-start-month-3");
    let date = editor.read_with(&cx, |e, cx| e.date.read(cx).date(cx));
    assert_eq!(date.get_modifier(), Modifier::Range);
    assert_eq!(date.get_month(), 3);
    assert_eq!(date.get_year(), 1755);
    assert!(cx.debug_bounds("date-preview").is_some());
}

/// The preview of the date field and the sheet's civil status: the date in words, and for another calendar its Gregorian date.
#[test]
fn date_field_preview() {
    use saga_app::ui::date_input::{Fields, preview};
    use saga_date::date::{Calendar, Date, Dmy};
    saga_app::i18n::init_language("en_US");
    let mut fields = Fields::of(&Date::new());
    fields.calendar = Calendar::French;
    fields.start = Dmy::new(19, 3, 13, false);
    let text = preview(&fields.build().unwrap());
    assert!(text.starts_with("19 Frimaire year 13"), "{text}");
    assert!(
        text.ends_with("10 December 1804 in the Gregorian calendar"),
        "{text}"
    );
    fields.calendar = Calendar::Gregorian;
    fields.start = Dmy::new(0, 0, 1850, false);
    assert_eq!(
        saga_app::ui::date_input::gregorian(&fields.build().unwrap()),
        None
    );
    assert_eq!(
        preview(
            &fields
                .with_kind(saga_app::ui::date_input::Kind::About)
                .build()
                .unwrap()
        ),
        "about 1850"
    );
}

/// The sheet's map, between the families and the notes: its "Enlarge" button opens the same places larger, over the window; Escape or the cross closes it; neither map opens a place when a marker is clicked. No tile is downloaded.
#[gpui::test]
async fn sheet_map_opens_larger_over_the_sheet(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("sheet-map");
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    gpui::size(gpui::px(1700.), gpui::px(3200.)),
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| Workspace::new(window, cx))
            })
        })
        .await
        .unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), cx);
    let workspace = window.root(&mut cx).unwrap();
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    let small = workspace.read_with(&cx, |ws, _| ws.person_map.clone());
    let places = small.read_with(&cx, |m, _| m.places().to_vec());
    assert!(!places.is_empty(), "the home person has places");
    assert!(cx.debug_bounds("sheet-map").is_some());
    // A marker of the small map opens nothing.
    let marker = format!("map-place-{}", places[0].handle);
    if let Some(bounds) = cx.debug_bounds(Box::leak(marker.clone().into_boxed_str())) {
        cx.simulate_click(bounds.center(), gpui::Modifiers::none());
        cx.run_until_parked();
        workspace.read_with(&cx, |ws, _| assert!(ws.editor().is_none()));
    }
    let open = |cx: &mut VisualTestContext| {
        let expand = cx.debug_bounds("map-expand").expect("the Enlarge button");
        cx.simulate_click(expand.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    };
    open(&mut cx);
    let large = workspace.read_with(&cx, |ws, _| ws.person_map_large.clone().expect("open"));
    large.read_with(&cx, |m, _| {
        assert_eq!(m.places(), places.as_slice());
        assert!(m.inert && !m.compact);
    });
    assert!(cx.debug_bounds("map-overlay").is_some());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(ws.person_map_large.is_none()));
    open(&mut cx);
    let close = cx.debug_bounds("map-overlay-close").expect("the cross");
    cx.simulate_click(close.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert!(ws.person_map_large.is_none()));
}

/// `EditPrimary.close`: Cancel asks before losing changes (`SaveDialog`), and only then; the preference "Suppress warning when canceling with changed data" silences it.
#[gpui::test]
async fn cancel_asks_before_losing_changes(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, home) = open(cx, "editor-cancel").await;
    let _turn = DONT_ASK.lock().unwrap_or_else(|e| e.into_inner());
    let start = |cx: &mut VisualTestContext| {
        workspace.update_in(cx, |ws, window, cx| {
            ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
        });
        event_editor(&workspace, cx)
    };
    let change = |editor: &Entity<EventEditor>, cx: &mut VisualTestContext| {
        editor.update_in(cx, |e, window, cx| {
            e.set_type(EventType::BURIAL, cx);
            e.set_date_text("12 June 1901", window, cx);
            // The images of a record go to the one of the type shown, as the save does.
            let shown = e.type_of(&e.blocks()[0], cx);
            assert_eq!(shown.value(), EventType::BURIAL);
        });
    };
    let cancel = |editor: &Entity<EventEditor>, cx: &mut VisualTestContext| {
        editor.update(cx, |_, cx| cx.emit(EditorEvent::Cancel));
        cx.run_until_parked();
    };
    let closed = |cx: &VisualTestContext| workspace.read_with(cx, |ws, _| ws.editor().is_none());
    let events = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_events())
    };
    let before = events(&cx);

    // Nothing changed: no question.
    let editor = start(&mut cx);
    cancel(&editor, &mut cx);
    assert!(!cx.has_pending_prompt());
    assert!(closed(&cx));

    // Cancel keeps the editor and what was typed; Close without saving loses it.
    let editor = start(&mut cx);
    change(&editor, &mut cx);
    cancel(&editor, &mut cx);
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(!closed(&cx));
    cancel(&editor, &mut cx);
    cx.simulate_prompt_answer("Close without saving");
    cx.run_until_parked();
    assert!(closed(&cx));
    assert_eq!(events(&cx), before);

    // Save saves, as the editor's button.
    let editor = start(&mut cx);
    change(&editor, &mut cx);
    cancel(&editor, &mut cx);
    cx.simulate_prompt_answer("Save");
    cx.run_until_parked();
    assert!(closed(&cx));
    assert_eq!(events(&cx), before + 1);

    // The preference silences the question..
    let editor = start(&mut cx);
    change(&editor, &mut cx);
    saga_app::settings::set("interface.dont-ask", true);
    cancel(&editor, &mut cx);
    saga_app::settings::set("interface.dont-ask", false);
    assert!(!cx.has_pending_prompt());
    assert!(closed(&cx));
}

/// "+ Person concerned": the event of someone is on the sheet of another too, as their own; the question that deletes it can take it off one sheet only.
#[gpui::test]
async fn an_event_concerns_someone_else(cx: &mut TestAppContext) {
    use saga_app::person::sheet::model::PersonSheet;

    let (workspace, mut cx, _dir, home) = open(cx, "editor-concerned").await;
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1600.)));
    let click = |selector: &'static str, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        let bounds = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector}"));
        cx.simulate_click(bounds.center(), gpui::Modifiers::default());
        cx.run_until_parked();
    };
    let other = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_saga_id("I0107").unwrap().unwrap();
        person.handle.unwrap()
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    let editor = event_editor(&workspace, &cx);

    // A birth is of one person.
    editor.update(&mut cx, |e, cx| e.set_type(EventType::BIRTH, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("event-concerned").is_none());
    editor.update(&mut cx, |e, cx| e.set_type(EventType::CENSUS, cx));
    click("event-concerned", &mut cx);
    editor.update_in(&mut cx, |e, window, cx| {
        assert_eq!(e.blocks[0].presence, Presence::Concerned);
        // Another role, then this one again: one line for them.
        e.blocks[0].presence = Presence::Witness;
        e.add_presence(0, Who::Tree(other.clone()), "x".into(), window, cx);
        e.blocks[0].presence = Presence::Concerned;
        e.add_presence(0, Who::Tree(other.clone()), "x".into(), window, cx);
        assert_eq!(e.blocks[0].added.len(), 1);
    });
    save(&editor, &mut cx);

    let event = workspace.read_with(&cx, |ws, _| {
        let person = ws.tree().unwrap().db.get_person_from_handle(&home).unwrap();
        let last = person.get_event_ref_list().last().unwrap();
        last.r#ref.clone().unwrap()
    });
    let shown = |person: &str, cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let sheet = PersonSheet::build(&ws.tree().unwrap().db, person).unwrap();
            let line = sheet.events.into_iter().find(|e| e.handle == event)?;
            Some((line.role, line.participants.len()))
        })
    };
    assert_eq!(shown(&home, &cx), Some((None, 1)));
    assert_eq!(shown(&other, &cx), Some((None, 1)));

    // From the sheet of the other: off that sheet only.
    workspace.update_in(&mut cx, |ws, window, cx| {
        let target = EventTarget::Person(other.clone());
        ws.edit_event(target, Some(event.clone()), window, cx)
    });
    cx.run_until_parked();
    let editor = event_editor(&workspace, &cx);
    editor.update(&mut cx, |_, cx| {
        cx.emit(EventRequest::Delete(event.clone()))
    });
    cx.run_until_parked();
    cx.simulate_prompt_answer("Take off this sheet only");
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_none()));
    assert_eq!(shown(&other, &cx), None);
    assert_eq!(shown(&home, &cx), Some((None, 0)));
}

/// The actions of a source leave its title a width to be read in, however long it is: beside it when the card is wide, under it in the narrow column of the event's window.
#[gpui::test]
async fn a_source_keeps_a_readable_title(cx: &mut TestAppContext) {
    use saga_app::records::event_sources::CitationRow;
    const TITLE: &str = "source-title-Archives départementales de Synthétie-Maritime, registres paroissiaux et d'état civil de Synthville";
    let row = CitationRow {
        handle: "synthetic".into(),
        title: TITLE.trim_start_matches("source-title-").to_owned(),
        page: "vue 122, acte n° 3".into(),
        link: Some("https://archives.example/ark:/1/2".into()),
        media: Vec::new(),
    };
    let (workspace, mut cx, _dir, home) = open(cx, "editor-source-title").await;

    // The window of an event, wide then narrow.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_event(EventTarget::Person(home.clone()), None, window, cx)
    });
    let event = event_editor(&workspace, &cx);
    event.update(&mut cx, |e, cx| {
        e.blocks[0].citations.push(row.clone());
        cx.notify();
    });
    for width in [1500., 800.] {
        cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(900.)));
        cx.run_until_parked();
        let panel = cx.debug_bounds("event-sources").unwrap();
        let title = cx.debug_bounds(TITLE).unwrap();
        assert!(title.size.width >= gpui::px(150.), "{width}: {title:?}");
        for button in ["event-open-0", "event-source-edit-0", "event-source-off-0"] {
            let button = cx.debug_bounds(button).unwrap();
            assert!(button.right() <= panel.right(), "{width}: {button:?}");
            assert!(button.top() >= title.bottom(), "{width}: {button:?}");
        }
    }
    event.update(&mut cx, |_, cx| cx.emit(EditorEvent::Cancel));
    cx.run_until_parked();

    // The page of a person has the room for one line.
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(1400.)));
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let page = person_editor(&workspace, &cx);
    page.update(&mut cx, |e, cx| {
        e.blocks_mut()[0].citations.push(row);
        cx.notify();
    });
    cx.run_until_parked();
    let title = cx.debug_bounds(TITLE).unwrap();
    let button = cx.debug_bounds("person-birth-source-off-0").unwrap();
    assert!(button.left() >= title.right(), "{title:?} {button:?}");
    assert!(button.top() < title.bottom(), "{title:?} {button:?}");
}
