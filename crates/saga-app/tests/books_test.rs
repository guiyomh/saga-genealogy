//! The books of the Reports section (`saga_app::reports::books`, `saga_app::reports::view::books`), after Gramps' book dialog (gramps/gui/plug/report/_bookdialog.py): a book made, set up, saved to `books.xml` and written in PDF.

mod common;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::reports::books::{self, Books, family_book};
use saga_app::reports::model::Active;
use saga_app::reports::view::ReportsView;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::pyvalue::PyValue;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_reports::report::book::BookItem;
use saga_reports::report::constants::CATEGORY_TEXT;

fn path(dir: &TempDir, name: &str) -> String {
    dir.file(name).to_string_lossy().into_owned()
}

/// `draw_avail_list`: the text reports and the book items, by name; no drawn report, which Saga cannot put in a book.
#[test]
fn the_available_items_are_the_text_ones() {
    saga_app::i18n::init_language("en_US");
    let items = books::available();
    let names: Vec<String> = items.iter().map(|p| p.name()).collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted);
    assert!(items.iter().all(|p| p.category == CATEGORY_TEXT));
    for id in ["simple_book_title", "table_of_contents", "descend_report"] {
        assert!(items.iter().any(|p| p.id == id), "{id}");
    }
}

/// `_initialize_options`: a new item is about the active person when the last person of its report is not in the tree, else about the last person.
#[test]
fn a_new_item_is_about_the_active_person() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("books-new-item");
    let options = path(&dir, "report_options.xml");
    let db = example_db();
    let person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let active = Active {
        person: person.handle.clone(),
        family: None,
    };
    let item = books::new_item(&db, "descend_report", &active, &options).unwrap();
    assert_eq!(item.options_dict()["pid"].py_str(), "I0044");
    let row = books::row(&db, &item);
    assert!(row.subject.contains("Lewis Anderson"), "{row:?}");
    assert_eq!(row.warning, None);
    // The last person of the report.
    let mut form = saga_app::reports::model::ReportForm::open(
        &db,
        saga_app::reports::model::report("descend_report").unwrap(),
        &Active::default(),
        &options,
    )
    .unwrap();
    form.set_value("pid", PyValue::Str("I0001".to_owned()));
    form.save().unwrap();
    let item = books::new_item(&db, "descend_report", &active, &options).unwrap();
    assert_eq!(item.options_dict()["pid"].py_str(), "I0001");
}

/// The names of the books: free for a new one, never empty, never that of another book.
#[test]
fn a_book_never_takes_the_name_of_another() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("books-names");
    let db = example_db();
    let mut books = Books::open(&db, &path(&dir, "books.xml"), "");
    assert_eq!(books.add_book(), "New Book");
    assert_eq!(books.add_book(), "New Book 2");
    assert!(books.rename("New Book 2", " ").is_err());
    assert!(books.rename("New Book 2", "New Book").is_err());
    assert_eq!(
        books.rename("New Book 2", " Zoé \"1\" ").unwrap(),
        "Zoé \"1\""
    );
    books.save().unwrap();
    let again = Books::open(&db, &path(&dir, "books.xml"), "");
    assert!(!again.damaged());
    assert_eq!(again.list.get_book_names(), ["New Book", "Zoé \"1\""]);
}

/// A file with a report nobody knows is read up to it, as in Gramps; before Saga writes it again, it keeps a copy, so that no book is lost.
#[test]
fn a_file_read_in_part_is_copied_before_it_is_written() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("books-damaged");
    let file = path(&dir, "books.xml");
    let text = "<booklist><book name=\"A\" database=\"\"/><book name=\"B\" database=\"\"><item name=\"an_addon\"/></book><book name=\"C\" database=\"\"/></booklist>";
    std::fs::write(&file, text).unwrap();
    let db = example_db();
    let mut books = Books::open(&db, &file, "");
    assert!(books.damaged());
    assert_eq!(books.list.get_book_names(), ["A"]);
    books.add_book();
    books.save().unwrap();
    let copy = books.copy.clone().unwrap();
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), text);
    // Once.
    books.save().unwrap();
    assert_eq!(books.copy, Some(copy));
    assert!(!Books::open(&db, &file, "").damaged());
}

async fn open_reports(
    dir: &TempDir,
    cx: &mut TestAppContext,
) -> (Entity<ReportsView>, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let tree = example_saga(&dir.file("example.saga"));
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(3000.)));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let (options, books) = (path(dir, "report_options.xml"), path(dir, "books.xml"));
    view.update(&mut cx, |v, _| {
        v.options_file = options;
        v.books.file = Some(books);
    });
    let tree = session::open_tree(&tree, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    cx.run_until_parked();
    (view, cx)
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    let bounds = cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

fn names(view: &Entity<ReportsView>, cx: &VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, _| {
        v.books.rows.iter().map(|r| r.name.clone()).collect()
    })
}

/// A book from its first click to its PDF: made, named, filled, ordered, set up, written, then deleted; the file follows each change.
#[gpui::test]
async fn a_book_is_made_on_the_screen(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-screen");
    let (view, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    let saved = || std::fs::read_to_string(dir.file("books.xml")).unwrap();
    click(cx, "book-new");
    assert_eq!(
        view.read_with(cx, |v, _| v.books.name().map(str::to_owned)),
        Some("New Book".to_owned())
    );
    assert!(!view.read_with(cx, |v, _| v.book_ready()));
    // The name is typed in its field.
    click(cx, "book-name");
    cx.simulate_input(" of Lewis");
    cx.run_until_parked();
    assert!(saved().contains("of Lewis"), "{}", saved());

    // "Add a page" shows the pages in the place of those of the book; a click on one adds it and comes back.
    click(cx, "book-add");
    assert!(cx.debug_bounds("book-add").is_none());
    click(cx, "book-add-cancel");
    assert!(cx.debug_bounds("book-add-descend_report").is_none());
    for page in [
        "book-add-descend_report",
        "book-add-simple_book_title",
        "book-add-table_of_contents",
    ] {
        click(cx, "book-add");
        click(cx, page);
    }
    assert_eq!(
        names(&view, cx),
        ["Descendant Report", "Title Page", "Table Of Contents"]
    );
    click(cx, "book-item-up-1");
    click(cx, "book-item-up-2");
    assert_eq!(
        names(&view, cx),
        ["Title Page", "Table Of Contents", "Descendant Report"]
    );
    // The ends of the list do not move.
    click(cx, "book-item-up-0");
    click(cx, "book-item-down-2");
    click(cx, "book-item-down-0");
    click(cx, "book-item-remove-0");
    assert_eq!(names(&view, cx), ["Title Page", "Descendant Report"]);

    // Set up an item: the book keeps its options, not the report's own file.
    click(cx, "book-item-setup-1");
    assert!(cx.debug_bounds("reports-export").is_none());
    view.update(cx, |v, cx| {
        v.set_option("pid", PyValue::Str("I0044".to_owned()), cx);
        v.set_option("gen", PyValue::Int(3), cx);
    });
    cx.run_until_parked();
    assert!(saved().contains("name=\"gen\" type=\"int\" value=\"3\""));
    assert!(!dir.file("report_options.xml").exists());
    click(cx, "book-back");
    let row = view.read_with(cx, |v, _| v.books.rows[1].clone());
    assert!(row.subject.contains("Lewis Anderson"), "{row:?}");

    click(cx, "export-paper-A3");
    assert!(saved().contains("<paper name=\"A3\"/>"));
    let file = dir.file("book.pdf");
    view.update(cx, |v, cx| v.write_book(file.clone(), false, cx));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |v, _| v.exported.clone()),
        Some(Ok(saga_model::path::text(&file)))
    );
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));

    // Opened again, the book is the same.
    view.update_in(cx, |v, window, cx| {
        v.show_overview(cx);
        let name = v.books.books.as_ref().unwrap().list.get_book_names()[0].clone();
        v.open_book(&name, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(names(&view, cx), ["Title Page", "Descendant Report"]);
    assert_eq!(
        view.read_with(cx, |v, _| v.choice.as_ref().unwrap().paper.clone()),
        "A3"
    );
    assert_eq!(view.read_with(cx, |v, _| v.books.other_tree.clone()), None);

    click(cx, "book-delete");
    assert!(saved().contains("of Lewis"));
    click(cx, "book-delete-confirm");
    assert!(!saved().contains("<book "));
    assert_eq!(
        view.read_with(cx, |v, _| v.books.name().map(str::to_owned)),
        None
    );
}

/// A book of another tree says so, its missing people are named and never replaced, a drawn report is flagged, and the export says which report failed.
#[gpui::test]
async fn a_book_of_another_tree_keeps_its_people(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-other-tree");
    let text = "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<booklist><book name=\"Other\" database=\"/other.saga\"><item name=\"descend_report\"><option name=\"pid\" type=\"str\" value=\"I9999\"/><style name=\"default\"/></item><item name=\"fan_chart\"><style name=\"default\"/></item></book></booklist>";
    std::fs::write(dir.file("books.xml"), text).unwrap();
    let (view, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    click(cx, "book-0");
    view.read_with(cx, |v, _| {
        assert_eq!(v.books.other_tree.as_deref(), Some("/other.saga"));
        let warnings: Vec<_> = v.books.rows.iter().map(|r| r.warning.clone()).collect();
        assert_eq!(warnings[0].as_deref(), Some("Not in this tree: I9999"));
        assert!(warnings[1].is_some());
    });
    // Looking changes nothing.
    assert_eq!(
        std::fs::read_to_string(dir.file("books.xml")).unwrap(),
        text
    );
    let file = dir.file("book.pdf");
    view.update(cx, |v, cx| v.write_book(file.clone(), false, cx));
    cx.run_until_parked();
    let error = view
        .read_with(cx, |v, _| v.exported.clone())
        .unwrap()
        .unwrap_err();
    assert!(error.0.contains("Descendant Report"), "{error}");
    assert!(!file.exists());
}

/// A book opened from the foot of the overview, where the books are, shows its top.
#[gpui::test]
async fn a_book_opens_at_its_top(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-scroll");
    let (view, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(600.)));
    cx.run_until_parked();
    let before = cx.debug_bounds("overview-books").unwrap().top();
    cx.simulate_event(gpui::ScrollEvent {
        position: gpui::point(gpui::px(1000.), gpui::px(300.)),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(-5000.))),
        ..Default::default()
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("overview-books").unwrap().top() < before);
    view.update_in(cx, |v, window, cx| {
        v.new_book(window, cx);
        for _ in 0..12 {
            v.add_item("summary", cx);
        }
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("book-name").unwrap().top() > gpui::px(0.));
}

/// The family of a Family Group report comes before the filters named after it, with a button to choose another, and nothing goes out of its card in a narrow window.
#[gpui::test]
async fn the_family_of_an_item_is_chosen_first(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-family");
    let (view, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(3000.)));
    view.update_in(cx, |v, window, cx| {
        v.new_book(window, cx);
        v.add_item("family_group", cx);
        v.set_up_item(0, window, cx);
    });
    cx.run_until_parked();
    let change = cx.debug_bounds("option-family_id-change").unwrap();
    let card = cx.debug_bounds("reports-heading").unwrap();
    for i in 0..4 {
        let filter = cx
            .debug_bounds(Box::leak(format!("option-filter-{i}").into_boxed_str()))
            .unwrap();
        assert!(change.top() < filter.top());
        assert!(filter.right() <= card.right(), "{i}: {filter:?} {card:?}");
    }
    assert!(change.right() <= card.right(), "{change:?} {card:?}");
    cx.simulate_click(change.center(), Modifiers::none());
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert!(v.is_picking()));
}

/// A new book starts in the first theme; its look is chosen on its screen and saved with it.
#[gpui::test]
async fn the_look_of_a_book_is_chosen_on_its_screen(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-look");
    let (_, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    let saved = || std::fs::read_to_string(dir.file("books.xml")).unwrap();
    click(cx, "book-new");
    assert!(saved().contains(r#"<theme name="album" map="0" records="none"/>"#));
    click(cx, "book-map-on");
    click(cx, "book-records-page");
    click(cx, "book-theme-lignees");
    assert!(saved().contains(r#"<theme name="lignees" map="1" records="page"/>"#));
    // The simple look has neither map nor records.
    click(cx, "book-theme-simple");
    assert!(!saved().contains("<theme "));
    assert!(cx.debug_bounds("book-map-on").is_none());
}

/// The book of a person's family: its pages are about them, and one that would be empty is left out.
#[test]
fn the_book_of_a_family_has_the_pages_it_can_fill() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let ids = |gid: &str| -> Vec<String> {
        let (_, items) = family_book(&db, gid).unwrap();
        items.iter().map(|i| i.get_name().to_owned()).collect()
    };
    let (title, items) = family_book(&db, "I0044").unwrap();
    assert!(title.contains("Garner"), "{title}");
    assert_eq!(items.first().unwrap().get_name(), "simple_book_title");
    assert_eq!(items.last().unwrap().get_name(), "alphabetical_index");
    let value = |item: &BookItem, name: &str| {
        let option = item.option_class.menu.get_option_by_name(name)?;
        Some(option.get_value().py_str())
    };
    for item in &items {
        if let Some(pid) = value(item, "pid").filter(|_| item.get_name() != "records") {
            assert_eq!(pid, "I0044", "{}", item.get_name());
        }
    }
    // Their couple first, then their parents and their grandparents, each once.
    let families: Vec<String> = items.iter().filter_map(|i| value(i, "family_id")).collect();
    assert_eq!(families[0], "F0017");
    assert!(families.len() > 1);
    let once: std::collections::HashSet<_> = families.iter().collect();
    assert_eq!(once.len(), families.len());
    let own = ids("I0044");
    // Their parents are not known as their parents by birth, whom alone the list of the ancestors follows.
    assert!(!own.iter().any(|i| i == "ancestor_report"));
    assert!(ids("I0017").iter().any(|i| i == "ancestor_report"));
    for id in [
        "det_ancestor_report",
        "det_descendant_report",
        "birthday_report",
    ] {
        assert!(own.iter().any(|i| i == id), "{id}");
    }
    // Someone without known parents has no pages of ancestors.
    let top = db
        .iter_people()
        .filter_map(Result::ok)
        .find(|p| p.get_main_parents_family_handle().is_none())
        .unwrap();
    let top = ids(top.get_saga_id().unwrap());
    assert!(
        !top.iter().any(|i| i.contains("ancestor_report")),
        "{top:?}"
    );
    assert!(family_book(&db, "I9999").is_none());
}

/// On an empty book, one click makes the book of the active person's family; its pages then change like any others.
#[gpui::test]
async fn an_empty_book_is_filled_from_a_person(cx: &mut TestAppContext) {
    let dir = TempDir::new("books-fill");
    let (view, mut cx) = open_reports(&dir, cx).await;
    let cx = &mut cx;
    click(cx, "book-new");
    click(cx, "book-fill-other");
    view.update_in(cx, |v, window, cx| v.fill_book("I0044", window, cx));
    cx.run_until_parked();
    let name = view.read_with(cx, |v, _| v.books.name().unwrap().to_owned());
    assert!(name.contains("Garner"), "{name}");
    let count = names(&view, cx).len();
    assert!(count > 8, "{count}");
    assert!(cx.debug_bounds("book-fill").is_none());
    assert!(view.read_with(cx, |v, _| v.books.rows.iter().all(|r| r.warning.is_none())));
    click(cx, "book-item-remove-1");
    assert_eq!(names(&view, cx).len(), count - 1);
    // While it is made, the screen says so.
    let file = dir.file("family.pdf");
    view.update(cx, |v, cx| v.write_book(file.clone(), false, cx));
    view.read_with(cx, |v, _| assert!(v.exporting));
    cx.run_until_parked();
    assert!(cx.debug_bounds("reports-exporting").is_none());
    assert_eq!(
        view.read_with(cx, |v, _| v.exported.clone()),
        Some(Ok(saga_model::path::text(&file)))
    );
}
