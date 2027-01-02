//! The "To do" screen, its dialogs, the panel of the person sheet and the choice of the preferences (`saga_app::todo`), headless, on the example tree of Gramps.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::session;
use saga_app::shell::section::Section;
use saga_app::shell::{TodoDialog, Workspace};
use saga_app::todo::model::{Grouping, OTHERS, Status, Tab};
use saga_calc::records::score::board;
use saga_calc::records::{Act, Level, is_record, wanted};
use saga_db::DbGeneric;
use saga_model::SagaType;
use saga_model::citation::Citation;
use saga_model::eventtype::EventType;

fn bounds(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
}

fn click(cx: &mut VisualTestContext, id: &str) {
    let point = bounds(cx, id).expect(id).center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
}

/// The ancestors of the example have no source: every other event of their records gets that of the home person's birth.
fn cite_some(db: &mut DbGeneric) {
    let home = db.get_default_handle().unwrap();
    let person = db.get_person_from_handle(&home).unwrap();
    let birth = person.get_birth_ref().unwrap().r#ref.clone().unwrap();
    let birth = db.get_event_from_handle(&birth).unwrap();
    let citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    let events: Vec<_> = board(db, &home)
        .records
        .into_iter()
        .filter_map(|record| record.event)
        .step_by(2)
        .collect();
    for event in events {
        let mut event = db.get_event_from_handle(&event).unwrap();
        // Each has its own.
        let mut citation = Citation {
            handle: None,
            saga_id: None,
            ..citation.clone()
        };
        let handle = db
            .with_txn("cite", |db, trans| db.add(&mut citation, trans, true))
            .unwrap();
        event.citation_list = vec![handle];
        saga_usecases::edit::save_event(db, &mut event).unwrap();
    }
}

async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir) {
    open_with(cx, tag, cite_some).await
}

/// The example tree once `prepare` has changed it.
async fn open_with(
    cx: &mut TestAppContext,
    tag: &str,
    prepare: fn(&mut DbGeneric),
) -> (Entity<Workspace>, VisualTestContext, TempDir) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let size = gpui::size(gpui::px(1440.), gpui::px(3000.));
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    gpui::Point::default(),
                    size,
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
    let mut tree = session::open_tree(&path, false).unwrap();
    prepare(&mut tree.db);
    let sites = dir.file("web-search");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.web_search_dir = sites;
        ws.set_tree(tree, window, cx);
    });
    cx.run_until_parked();
    (workspace, cx, dir)
}

fn level(cx: &VisualTestContext, ws: &Entity<Workspace>) -> Level {
    ws.read_with(cx, |ws, _| wanted(&ws.tree().unwrap().db))
}

/// The statuses of the lines shown.
fn statuses(cx: &VisualTestContext, ws: &Entity<Workspace>) -> Vec<Status> {
    ws.read_with(cx, |ws, cx| {
        let rows = ws.todo_view().read(cx).rows();
        rows.iter()
            .filter_map(|r| r.item.as_ref())
            .map(|i| i.status)
            .collect()
    })
}

/// The list is grouped, folded, limited to a branch; the tab of what is to be finished comes with a higher level, which the light of everyone follows.
#[gpui::test]
async fn the_lists_follow_what_is_chosen(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-lists").await;
    click(&mut cx, "rail-Todo");
    assert!(bounds(&mut cx, "todo-percent").is_some());
    assert!(bounds(&mut cx, "todo-tab-Finish").is_none());
    let (all, branches, sourced) = ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        assert!(!view.rows().is_empty());
        assert_eq!(view.rows().len(), view.board().missing().len());
        let sourced = view.board().count(Level::Sourced);
        (view.rows().len(), view.board().branches.clone(), sourced)
    });
    assert!(sourced > 0);

    // A branch alone, then all of them again.
    let branch = branches[0].sosa;
    click(&mut cx, &format!("todo-branch{branch}"));
    let some = statuses(&cx, &ws).len();
    assert_eq!(some, branches[0].total - branches[0].sourced);
    assert!(some < all);
    click(&mut cx, "todo-all-branches");
    assert_eq!(statuses(&cx, &ws).len(), all);

    // By branch, each group has the lines of one; a group folds.
    click(&mut cx, "todo-by-Branch");
    ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        let count: usize = view.groups().iter().map(|g| g.rows.len()).sum();
        assert_eq!(count, all);
        assert!(view.groups().windows(2).all(|g| g[0].key < g[1].key));
    });
    ws.update(&mut cx, |ws, cx| {
        ws.todo_view()
            .clone()
            .update(cx, |view, cx| view.set_grouping(Grouping::Generation, cx));
    });
    cx.run_until_parked();
    let (group, row) = ws.read_with(&cx, |ws, cx| {
        let group = &ws.todo_view().read(cx).groups()[0];
        (format!("todo-group{}", group.key), group.rows[0])
    });
    assert!(bounds(&mut cx, &format!("todo{row}")).is_some());
    click(&mut cx, &group);
    assert!(bounds(&mut cx, &format!("todo{row}")).is_none());
    click(&mut cx, &group);

    // The level, from the screen.
    click(&mut cx, "todo-level");
    click(&mut cx, "todo-level-image");
    assert_eq!(level(&cx, &ws), Level::Image);
    click(&mut cx, "todo-tab-Finish");
    ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        assert_eq!(
            view.rows().len(),
            sourced - view.board().count(Level::Image)
        );
        assert!(
            view.rows()
                .iter()
                .all(|row| row.item.as_ref().unwrap().step.as_ref().unwrap().level == Level::Image)
        );
    });

    // "Not needed" finishes the record; undoing brings it back.
    let (first, count) = ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        (view.groups()[0].rows[0], view.rows().len())
    });
    click(&mut cx, &format!("todo{first}-skip"));
    assert_eq!(statuses(&cx, &ws).len(), count - 1);
    ws.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    assert_eq!(statuses(&cx, &ws).len(), count);
}

/// A search is noted from the list, marked as not found, then goes last; it is among the user's searches and on the sheet.
#[gpui::test]
async fn a_search_is_noted(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-note").await;
    click(&mut cx, "rail-Todo");
    let (row, person) = ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        let row = view.groups()[0].rows[0];
        (row, view.rows()[0].person.clone())
    });
    click(&mut cx, &format!("todo{row}-note"));
    let dialog = ws.read_with(&cx, |ws, _| match ws.todo_dialog() {
        Some(TodoDialog::Search(dialog)) => dialog.clone(),
        _ => panic!("no dialog"),
    });
    dialog.update_in(&mut cx, |dialog, window, cx| {
        dialog.set_draft("Births of Laon, 1850: nothing", window, cx);
    });
    cx.run_until_parked();
    click(&mut cx, "todo-search-add");
    assert_eq!(dialog.read_with(&cx, |d, _| d.looks.len()), 1);
    dialog.update_in(&mut cx, |dialog, window, cx| {
        dialog.set_draft("Baptisms: nothing", window, cx);
    });
    // What is not added is kept too.
    click(&mut cx, "todo-search-save");
    assert!(ws.read_with(&cx, |ws, _| ws.todo_dialog().is_none()));
    assert_eq!(statuses(&cx, &ws)[0], Status::Notes(2));

    click(&mut cx, &format!("todo{row}-note"));
    click(&mut cx, "todo-search-lost");
    click(&mut cx, "todo-search-save");
    assert!(!statuses(&cx, &ws)[..1].contains(&Status::NotFound));
    click(&mut cx, "todo-tab-Searches");
    assert_eq!(statuses(&cx, &ws), [Status::NotFound]);

    // From the name to the sheet, where the last look is said.
    click(&mut cx, "todo0-name");
    ws.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Person);
        let sheet = ws.sheet().unwrap();
        assert_eq!(sheet.card.handle, person);
        let item = sheet
            .todo
            .items
            .iter()
            .find(|i| i.status == Status::NotFound)
            .unwrap();
        assert!(item.last.as_ref().unwrap().contains("Baptisms: nothing"));
    });
}

/// A task is added from the sheet, needs a name, takes an event, is done and kept, or is deleted; the panel folds.
#[gpui::test]
async fn the_sheet_has_its_own_tasks(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-sheet").await;
    let items =
        |cx: &VisualTestContext| ws.read_with(cx, |ws, _| ws.sheet().unwrap().todo.items.clone());
    let before = items(&cx).len();
    assert!(before > 0);
    click(&mut cx, "sheet-todo-add");
    // Without a name, the refusal leaves the dialog open.
    click(&mut cx, "todo-search-save");
    assert!(cx.has_pending_prompt());
    cx.simulate_prompt_answer("Close");
    cx.run_until_parked();
    let dialog = ws.read_with(&cx, |ws, _| match ws.todo_dialog() {
        Some(TodoDialog::Search(dialog)) => dialog.clone(),
        _ => panic!("no dialog"),
    });
    dialog.update_in(&mut cx, |dialog, window, cx| {
        dialog.set_title("Marriage contract", window, cx);
    });
    cx.run_until_parked();
    let event = dialog.read_with(&cx, |d, _| d.subject.events[0].clone());
    click(&mut cx, "todo-task-event1");
    click(&mut cx, "todo-search-save");
    let now = items(&cx);
    assert_eq!(now.len(), before + 1);
    assert_eq!(now[before].title, "Marriage contract");
    assert_eq!(
        (&now[before].event, &now[before].known),
        (&Some(event.0), &event.1)
    );

    // The task is in the main list, not in a tab apart.
    ws.update(&mut cx, |ws, cx| ws.set_section(Section::Todo, cx));
    let shown = |cx: &VisualTestContext| {
        ws.read_with(cx, |ws, cx| {
            let view = ws.todo_view().read(cx);
            let rows = view.rows().into_iter();
            rows.filter(|r| {
                r.item
                    .as_ref()
                    .is_some_and(|i| i.title == "Marriage contract")
            })
            .count()
        })
    };
    assert_eq!(shown(&cx), 1);
    // The note is not told twice on the sheet.
    ws.read_with(&cx, |ws, _| {
        let notes = &ws.sheet().unwrap().notes;
        assert!(!notes.iter().any(|note| note.contains("Marriage contract")));
    });
    ws.update(&mut cx, |ws, cx| ws.set_section(Section::Person, cx));
    cx.run_until_parked();

    // Done, it leaves both lists and is kept; taken up again, it comes back.
    click(&mut cx, &format!("sheet-todo{before}-done"));
    assert_eq!(items(&cx).len(), before);
    assert!(bounds(&mut cx, &format!("sheet-todo{before}")).is_none());
    ws.update(&mut cx, |ws, cx| ws.set_section(Section::Todo, cx));
    assert_eq!(shown(&cx), 0);
    click(&mut cx, "todo-tab-Searches");
    assert_eq!(statuses(&cx, &ws), [Status::Done]);
    ws.update(&mut cx, |ws, cx| ws.set_section(Section::Person, cx));
    cx.run_until_parked();
    click(&mut cx, "sheet-todo-finished");
    click(&mut cx, &format!("sheet-todo{before}-done"));
    assert_eq!(items(&cx).len(), before + 1);
    click(&mut cx, &format!("sheet-todo{before}-delete"));
    assert_eq!(items(&cx).len(), before);

    // A record of the sheet opens the search on other sites.
    if let Some(at) = items(&cx).iter().position(|item| item.searchable) {
        click(&mut cx, &format!("sheet-todo{at}-search"));
        assert!(ws.read_with(&cx, |ws, _| ws.web_search().is_some()));
        click(&mut cx, "web-search-close");
    }

    assert!(bounds(&mut cx, "sheet-todo0").is_some());
    click(&mut cx, "sheet-todo-toggle");
    assert!(bounds(&mut cx, "sheet-todo0").is_none());
    click(&mut cx, "sheet-todo-toggle");
    assert!(bounds(&mut cx, "sheet-todo0").is_some());
}

/// The task of someone who is not an ancestor is in the main list, in a last group which is open.
#[gpui::test]
async fn the_task_of_someone_else_is_shown(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-others").await;
    let other = ws.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let board = board(db, &db.get_default_handle().unwrap());
        let handles = db.get_person_handles();
        let is_ancestor = |h: &str| {
            let mut people = board.ancestors.iter();
            people.any(|a| a.person.handle.as_deref() == Some(h))
        };
        handles.into_iter().find(|h| !is_ancestor(h)).unwrap()
    });
    ws.update(&mut cx, |ws, cx| ws.select(&other, cx));
    cx.run_until_parked();
    click(&mut cx, "sheet-todo-add");
    let dialog = ws.read_with(&cx, |ws, _| match ws.todo_dialog() {
        Some(TodoDialog::Search(dialog)) => dialog.clone(),
        _ => panic!("no dialog"),
    });
    dialog.update_in(&mut cx, |dialog, window, cx| {
        dialog.set_title("Marriage contract", window, cx);
    });
    click(&mut cx, "todo-search-save");
    click(&mut cx, "rail-Todo");
    let (groups, title) = ws.read_with(&cx, |ws, cx| {
        let view = ws.todo_view().read(cx);
        let last = view.rows().last().unwrap().item.clone().unwrap();
        (view.groups().to_vec(), last.title)
    });
    assert!(groups.len() > 2);
    assert_eq!(groups.last().unwrap().key, OTHERS);
    assert_eq!(title, "Marriage contract");
    let row = groups.last().unwrap().rows[0];
    assert!(bounds(&mut cx, &format!("todo{row}")).is_some());
}

/// A source is said not to be the record, on the timeline of the sheet, then to be it in the window of the citation; the count of the records follows.
#[gpui::test]
async fn a_source_is_not_the_record(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-not-record").await;
    let person = ws.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let board = board(db, &db.get_default_handle().unwrap());
        let record = board
            .records
            .iter()
            .find(|r| r.reached.level.is_some())
            .unwrap();
        board.ancestor(record).person.handle.clone().unwrap()
    });
    ws.update(&mut cx, |ws, cx| {
        ws.select(&person, cx);
        ws.set_section(Section::Person, cx);
    });
    cx.run_until_parked();
    let state = |cx: &VisualTestContext| {
        ws.read_with(cx, |ws, _| {
            let sheet = ws.sheet().unwrap();
            let lines = sheet.events.iter().enumerate();
            let (at, record, citation) = lines
                .flat_map(|(i, e)| e.citations.iter().map(move |c| (i, c)))
                .find_map(|(i, c)| Some((i, c.record?, c.handle.clone())))
                .unwrap();
            (sheet.todo.done, at, record, citation)
        })
    };
    let (done, _, is, citation) = state(&cx);
    assert!(is && done > 0);
    let link = (0..60)
        .map(|i| format!("ev{i}-is-record0"))
        .find(|id| bounds(&mut cx, id).is_some())
        .unwrap();
    click(&mut cx, &link);
    let (now, _, is, _) = state(&cx);
    assert!(!is);
    assert_eq!(now, done - 1);

    ws.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(saga_db::dbconst::ObjKey::Citation, &citation, window, cx);
    });
    cx.run_until_parked();
    click(&mut cx, "record-not-act0");
    click(&mut cx, "editor-save");
    cx.run_until_parked();
    let (now, _, is, _) = state(&cx);
    assert!(is);
    assert_eq!(now, done);
}

/// One more citation, "two deaths", on the first two deaths that have a date.
fn cite_two_deaths(db: &mut DbGeneric) {
    let deaths = db.iter_events().map(Result::unwrap);
    let mut events: Vec<_> = deaths
        .filter(|e| e.r#type.value() == EventType::DEATH && !e.date.is_empty())
        .take(2)
        .collect();
    let mut citation = db.iter_citations().next().unwrap().unwrap();
    (citation.handle, citation.saga_id) = (None, None);
    citation.page = "two deaths".to_owned();
    let citation = db
        .with_txn("cite", |db, trans| db.add(&mut citation, trans, true))
        .unwrap();
    for event in &mut events {
        event.citation_list = vec![citation.clone()];
        saga_usecases::edit::save_event(db, event).unwrap();
    }
}

/// A citation of two deaths has a box for each, and its window saves the one that changed: one Undo takes it back.
#[gpui::test]
async fn each_event_of_a_citation_has_its_box(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open_with(cx, "todo-two-deaths", cite_two_deaths).await;
    let (citation, events) = ws.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let mut citations = db.iter_citations().map(Result::unwrap);
        let citation = citations.find(|c| c.page == "two deaths").unwrap();
        let citation = citation.handle.unwrap();
        let events = db.find_backlink_handles(&citation, Some(&["Event"]));
        (citation, events)
    });
    assert_eq!(events.len(), 2);
    let are_records = |cx: &VisualTestContext| {
        ws.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let citation = db.get_citation_from_handle(&citation).unwrap();
            let is = events.iter().map(|(_, event)| {
                let event = db.get_event_from_handle(event).unwrap();
                let is = is_record(db, &event, &citation, Act::Death);
                (std::cmp::Reverse(event.date.get_sort_value()), is)
            });
            // As the window lists them: the latest first.
            let mut is: Vec<_> = is.collect();
            is.sort();
            is.into_iter().map(|(_, is)| is).collect::<Vec<_>>()
        })
    };
    ws.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(saga_db::dbconst::ObjKey::Citation, &citation, window, cx);
    });
    cx.run_until_parked();
    assert!(bounds(&mut cx, "record-not-act1").is_some());
    assert!(bounds(&mut cx, "record-not-act2").is_none());
    click(&mut cx, "record-not-act1");
    click(&mut cx, "editor-save");
    cx.run_until_parked();
    assert_eq!(are_records(&cx), [true, false]);
    ws.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(are_records(&cx), [true, true]);
}

/// The preferences choose the level, and say how many records have reached each one.
#[gpui::test]
async fn the_preferences_choose_the_level(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "todo-preferences").await;
    ws.update_in(&mut cx, |ws, window, cx| {
        ws.open_preferences(window, cx);
        ws.preferences().unwrap().clone().update(cx, |p, cx| {
            p.set_panel(saga_app::preferences::panels::Panel::Records, cx);
        });
    });
    cx.run_until_parked();
    click(&mut cx, "pref-level-people");
    assert_eq!(level(&cx, &ws), Level::People);
    ws.read_with(&cx, |ws, cx| {
        let tree = ws.preferences().unwrap().read(cx).tree.clone().unwrap();
        assert_eq!(tree.records.wanted, Level::People);
        let counts: Vec<usize> = tree.records.reached.iter().map(|(_, n)| *n).collect();
        assert!(counts[0] > 0 && counts.windows(2).all(|c| c[0] >= c[1]));
        assert!(counts[0] <= tree.records.total);
    });
    ws.update(&mut cx, |ws, cx| {
        ws.todo_view()
            .clone()
            .update(cx, |view, cx| view.set_tab(Tab::Ends, cx));
    });
}
