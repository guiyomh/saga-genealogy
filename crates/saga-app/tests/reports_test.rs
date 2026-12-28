//! The Reports section (`saga_app::reports::model`, `saga_app::reports::view`): the reports grouped as Gramps' Reports menu groups them, the options of a report as Gramps' report dialog sets them (the active person and family, the menu's handlers, the values saved to `report_options.xml`), then the screen in the main window.

mod common;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Modifiers, TestAppContext, VisualTestContext};
use saga_app::reports::model::{self as reports, Active, ReportForm};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::pyvalue::PyValue;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_reports::docgen::DocFormat;
use saga_reports::menu::OptionKind;
use saga_reports::registry::get_reg_reports;

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

/// `build_plugin_menu`: the categories sorted by their pair ("Graphs", "RepGraph", "RepText"), the reports of each by name; every report of the interface that Saga makes is there once.
#[test]
fn reports_are_grouped_as_the_reports_menu() {
    saga_app::i18n::init_language("en_US");
    let groups = reports::grouped();
    let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels, ["Graphs", "Graphical Reports", "Text Reports"]);
    for group in &groups {
        let names: Vec<String> = group.reports.iter().map(|p| p.name()).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "{}", group.label);
        assert!(group.reports.iter().all(|p| p.category == group.category));
    }
    let mut listed: Vec<&str> = groups
        .iter()
        .flat_map(|g| g.reports.iter().map(|p| p.id))
        .collect();
    listed.sort_unstable();
    let mut expected: Vec<&str> = get_reg_reports(true)
        .into_iter()
        .filter(|p| p.implemented())
        .map(|p| p.id)
        .collect();
    expected.sort_unstable();
    assert_eq!(listed, expected);
    assert_eq!(listed.len(), 25);
    assert!(listed.contains(&"det_descendant_report"));
    // The book items are not reports of the menu.
    assert!(!listed.contains(&"simple_book_title"));
}

/// Saga's list: five groups by what a report is about, fifteen entries; every report of the menu is under one entry, once, but the tag report and the note link report; each text has its French.
#[test]
fn the_list_sorts_the_reports_by_what_they_are_about() {
    saga_app::i18n::init_language("en_US");
    let shelves = reports::shelves();
    let labels: Vec<&str> = shelves.iter().map(|s| s.label).collect();
    assert_eq!(
        labels,
        [
            "One person",
            "Their ancestors",
            "Their descendants",
            "One family",
            "The whole tree"
        ]
    );
    let entries: Vec<&reports::Entry> = shelves.iter().flat_map(|s| &s.entries).collect();
    assert_eq!(entries.len(), 15);
    let mut listed: Vec<&str> = entries
        .iter()
        .flat_map(|e| e.variants.iter().map(|(_, id)| *id))
        .collect();
    listed.sort_unstable();
    let mut expected: Vec<&str> = reports::grouped()
        .into_iter()
        .flat_map(|g| g.reports)
        .map(|p| p.id)
        .filter(|id| !["tag_report", "notelinkreport"].contains(id))
        .collect();
    expected.sort_unstable();
    assert_eq!(listed, expected);
    // An entry with a choice names each of its reports.
    for entry in &entries {
        let named = entry.variants.iter().all(|(name, _)| !name.is_empty());
        assert_eq!(named, entry.variants.len() > 1, "{}", entry.name);
    }
    let (shelf, entry) = reports::entry_of("det_ancestor_report").unwrap();
    assert_eq!((shelf.key, entry.name), ("ancestors", "List of ancestors"));
    assert_eq!(entry.first(), "ancestor_report");
    assert!(reports::entry_of("tag_report").is_none());
    assert_eq!(reports::PAPERS, ["A4", "A3", "A5", "Letter"]);

    let saga = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../saga-usecases/po/fr.po"
    ))
    .unwrap();
    let gramps = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../upstream/po/fr.po"
    ))
    .unwrap();
    for text in reports::shelf_wording() {
        let entry = format!("msgid \"{text}\"\nmsgstr \"");
        assert!(saga.contains(&entry) || gramps.contains(&entry), "{text}");
    }
}

fn options_file(dir: &TempDir) -> String {
    dir.file("report_options.xml")
        .to_string_lossy()
        .into_owned()
}

/// A person with at least one family, and that family.
fn person_with_family(db: &saga_db::DbGeneric) -> (String, String, String) {
    let person = db
        .iter_people()
        .filter_map(Result::ok)
        .find(|p| !p.get_family_handle_list().is_empty() && p.saga_id.is_some())
        .unwrap();
    let family = db
        .get_family_from_handle(&person.get_family_handle_list()[0])
        .unwrap();
    (
        person.handle.clone().unwrap(),
        person.saga_id.clone().unwrap(),
        family.get_saga_id().cloned().unwrap(),
    )
}

/// `GuiPersonOption`: the center person is the active person, whatever was saved; without an active person, the saved one, then the home person.
#[test]
fn a_person_option_takes_the_active_person() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-person");
    let file = options_file(&dir);
    let db = example_db();
    let pdata = reports::report("det_descendant_report").unwrap();
    let (handle, gid, _) = person_with_family(&db);
    let active = Active {
        person: Some(handle),
        family: None,
    };
    let mut form = ReportForm::open(&db, pdata, &active, &file).unwrap();
    assert_eq!(form.option("pid").unwrap().get_value().py_str(), gid);
    form.save().unwrap();
    // Without an active person: the saved value.
    let form = ReportForm::open(&db, pdata, &Active::default(), &file).unwrap();
    assert_eq!(form.option("pid").unwrap().get_value().py_str(), gid);
    // Without a saved value: the home person.
    let other = TempDir::new("reports-person-home");
    let form = ReportForm::open(&db, pdata, &Active::default(), &options_file(&other)).unwrap();
    let home = db.get_default_person().unwrap().unwrap();
    assert_eq!(
        form.option("pid").unwrap().get_value().py_str(),
        home.get_saga_id().cloned().unwrap()
    );
    assert_eq!(
        reports::person_label(&db, &gid).unwrap(),
        format!(
            "{} ({gid})",
            saga_calc::display_name::displayer()
                .display(&db.get_person_from_saga_id(&gid).unwrap().unwrap())
                .unwrap()
        )
    );
}

/// `GuiFamilyOption.__initialize_family`: without an active family, the first family of the active person; its label names both parents.
#[test]
fn a_family_option_takes_the_family_of_the_active_person() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-family");
    let db = example_db();
    let pdata = reports::report("family_group").unwrap();
    let (handle, _, fid) = person_with_family(&db);
    let active = Active {
        person: Some(handle),
        family: None,
    };
    let form = ReportForm::open(&db, pdata, &active, &options_file(&dir)).unwrap();
    assert_eq!(form.option("family_id").unwrap().get_value().py_str(), fid);
    let label = reports::family_label(&db, &fid).unwrap();
    assert!(
        label.contains(" and ") && label.ends_with(&format!("({fid})")),
        "{label}"
    );
}

/// A change goes through the menu's handlers: in the complete individual report, "Include Source Information" off makes "Include sources notes" unavailable (`__sources_changed`); the person's name is in the filters (`__update_filters`).
#[test]
fn a_change_runs_the_menu_handlers() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-handlers");
    let db = example_db();
    let pdata = reports::report("indiv_complete").unwrap();
    let (handle, gid, _) = person_with_family(&db);
    let active = Active {
        person: Some(handle),
        family: None,
    };
    let mut form = ReportForm::open(&db, pdata, &active, &options_file(&dir)).unwrap();
    assert!(form.option("incsrcnotes").unwrap().get_available());
    form.set_value("cites", PyValue::Bool(false));
    assert!(!form.option("incsrcnotes").unwrap().get_available());
    assert!(form.options.options_dict["cites"].py_eq(&PyValue::Bool(false)));
    let name = saga_calc::display_name::displayer()
        .display(&db.get_person_from_saga_id(&gid).unwrap().unwrap())
        .unwrap();
    let filters = form.option("filter").unwrap().get_items(false).to_vec();
    assert!(
        filters.iter().any(|(_, text)| text.contains(&name)),
        "{filters:?}"
    );
}

/// The values are saved to `report_options.xml` and read back when the report opens again; Reset gives the defaults.
#[test]
fn values_are_saved_and_reset() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-saved");
    let file = options_file(&dir);
    let db = example_db();
    let pdata = reports::report("det_descendant_report").unwrap();
    let mut form = ReportForm::open(&db, pdata, &Active::default(), &file).unwrap();
    let default = form.option("gen").unwrap().get_value().clone();
    assert!(default.py_eq(&PyValue::Int(10)));
    form.set_value("gen", PyValue::Int(4));
    form.save().unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("det_descendant_report")
    );
    let mut form = ReportForm::open(&db, pdata, &Active::default(), &file).unwrap();
    assert!(
        form.option("gen")
            .unwrap()
            .get_value()
            .py_eq(&PyValue::Int(4))
    );
    form.reset(&db, &Active::default());
    assert!(form.option("gen").unwrap().get_value().py_eq(&default));
    form.save().unwrap();
    let form = ReportForm::open(&db, pdata, &Active::default(), &file).unwrap();
    assert!(form.option("gen").unwrap().get_value().py_eq(&default));
}

/// The values of the list options read and written as Gramps' widgets do.
#[test]
fn list_values_as_gramps_widgets() {
    assert_eq!(
        reports::text_lines(&reports::text_value("a\nb")),
        "a\nb".to_owned()
    );
    assert_eq!(
        reports::boolean_list(&PyValue::Str("True,False".into()), 3),
        vec![true, false, false]
    );
    assert_eq!(
        reports::boolean_list_value(&[true, false]).py_str(),
        "True,False"
    );
    let pairs = vec![
        ("Del Monte".to_owned(), "#ff0000".to_owned()),
        ("Garner".to_owned(), "#ffffff".to_owned()),
    ];
    let value = reports::surname_colors_value(&pairs);
    assert_eq!(
        value.py_str(),
        "Del Monte\u{b0}#ff0000\u{b0}Garner\u{b0}#ffffff\u{b0}"
    );
    assert_eq!(reports::surname_colors(&value), pairs);
    // The format before Gramps 3.0.2: separated by spaces.
    assert_eq!(
        reports::surname_colors(&PyValue::Str("Garner #ffffff".into())),
        vec![("Garner".to_owned(), "#ffffff".to_owned())]
    );
    assert_eq!(
        reports::id_list(&PyValue::Str(" I1  I2 ".into())),
        vec!["I1".to_owned(), "I2".to_owned()]
    );
}

/// Every option type of every report's menu has its widget: each report's screen draws, on Gramps' example. (`MediaOption` is only in a book item's menu.)
#[gpui::test]
async fn every_report_screen_draws(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("reports-screens");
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(4000.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    cx.run_until_parked();
    let rail = cx
        .debug_bounds("rail-Reports")
        .expect("the rail's Reports entry");
    cx.simulate_click(rail.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Reports
    );
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    view.update(&mut cx, |v, _| {
        v.options_file = options_file(&dir);
    });
    let mut kinds = std::collections::BTreeSet::new();
    // Every entry of Saga's list, then every choice of the entry.
    let listed: Vec<(usize, &'static str)> = reports::shelves()
        .into_iter()
        .flat_map(|shelf| shelf.entries)
        .flat_map(|entry| entry.variants.into_iter().map(|(_, id)| id).enumerate())
        .collect();
    {
        for (at, id) in listed {
            let pdata = reports::report(id).unwrap();
            let selector = if at == 0 {
                format!("report-{id}")
            } else {
                format!("report-variant-{id}")
            };
            let entry = cx
                .debug_bounds(Box::leak(selector.into_boxed_str()))
                .unwrap_or_else(|| panic!("the entry of {}", pdata.id));
            cx.simulate_click(entry.center(), Modifiers::none());
            cx.run_until_parked();
            let names = view.read_with(&cx, |v, _| {
                assert_eq!(v.screen, Some(pdata.id));
                let form = v.form.as_ref().unwrap_or_else(|| panic!("{}", pdata.id));
                form.categories()
                    .into_iter()
                    .flat_map(|(_, names)| names)
                    .map(|name| {
                        let option = form.option(&name).unwrap();
                        kinds.insert(option.kind.class_name());
                        (name, matches!(option.kind, OptionKind::Boolean))
                    })
                    .collect::<Vec<_>>()
            });
            // The first tick box of the screen is drawn.
            if let Some((name, _)) = names.iter().find(|(_, boolean)| *boolean) {
                assert!(
                    cx.debug_bounds(Box::leak(format!("option-{name}").into_boxed_str()))
                        .is_some(),
                    "{}: {name}",
                    pdata.id
                );
            }
        }
    }
    for kind in [
        "BooleanOption",
        "EnumeratedListOption",
        "NumberOption",
        "PersonOption",
        "FamilyOption",
        "FilterOption",
        "StringOption",
        "TextOption",
        "ColorOption",
        "PersonListOption",
        "PlaceListOption",
        "SurnameColorOption",
        "BooleanListOption",
    ] {
        assert!(kinds.contains(kind), "{kind}");
    }
}

/// A click on a tick box changes the option and saves it; a choice of a short list too.
#[gpui::test]
async fn a_click_changes_and_saves_an_option(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("reports-click");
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(4000.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let file = options_file(&dir);
    view.update_in(&mut cx, |v, window, cx| {
        v.options_file = file.clone();
        v.open("indiv_complete", window, cx);
    });
    cx.run_until_parked();
    let before = view.read_with(&cx, |v, _| {
        v.form
            .as_ref()
            .unwrap()
            .option("cites")
            .unwrap()
            .get_value()
            .truth()
    });
    let tick = cx.debug_bounds("option-cites").expect("the cites tick box");
    cx.simulate_click(tick.center(), Modifiers::none());
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        let form = v.form.as_ref().unwrap();
        assert_eq!(form.option("cites").unwrap().get_value().truth(), !before);
        assert_eq!(form.option("incsrcnotes").unwrap().get_available(), !before);
        assert!(v.save_error.is_none());
    });
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("indiv_complete"), "{saved}");
}

/// Saga's words where Gramps' text names Gramps or Graphviz, or numbers a second category; each has its French translation.
#[test]
fn texts_say_it_in_saga_words() {
    saga_app::i18n::init_language("en_US");
    assert_eq!(
        reports::wording("Report Options (2)"),
        "Display and privacy"
    );
    assert_eq!(reports::wording("Include (2)"), "Include, continued");
    assert_eq!(reports::wording("Gramps ID"), "ID");
    assert_eq!(reports::wording("Charts 1"), "Charts");
    assert_eq!(
        reports::wording("Produces relationship graphs using Graphviz."),
        "Produces relationship graphs."
    );
    assert_eq!(reports::wording("Center Person"), "Center Person");
    let po = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../saga-usecases/po/fr.po"
    ))
    .unwrap();
    for saga in reports::saga_wording() {
        let entry = format!("msgid \"{saga}\"\nmsgstr \"");
        let at = po.find(&entry).unwrap_or_else(|| panic!("{saga}"));
        assert!(!po[at + entry.len()..].starts_with('"'), "{saga}");
    }
    // No text of a report's screen names Gramps or Graphviz.
    let db = example_db();
    let dir = TempDir::new("reports-wording");
    for group in reports::grouped() {
        for pdata in group.reports {
            let form =
                ReportForm::open(&db, pdata, &Active::default(), &options_file(&dir)).unwrap();
            let mut texts = vec![pdata.name(), pdata.description()];
            for (category, names) in form.categories() {
                let shown = reports::wording(&category);
                assert!(
                    !shown.contains("(2)") && !shown.ends_with(" 1") && !shown.ends_with(" 2"),
                    "{}: {shown}",
                    pdata.id
                );
                texts.push(category);
                for name in names {
                    let option = form.option(&name).unwrap();
                    texts.push(option.get_label().to_owned());
                    texts.push(option.get_help().to_owned());
                }
            }
            for text in texts {
                let shown = reports::wording(&text);
                assert!(
                    !shown.contains("Gramps") && !shown.contains("Graphviz"),
                    "{}: {shown}",
                    pdata.id
                );
            }
        }
    }
}

/// A graph's screen has the Graphviz options Saga's layout reads (direction, pages, note), and only those.
#[test]
fn a_graph_shows_the_layout_options_saga_reads() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-graph");
    let db = example_db();
    let form = ReportForm::open(
        &db,
        reports::report("rel_graph").unwrap(),
        &Active::default(),
        &options_file(&dir),
    )
    .unwrap();
    let names: Vec<String> = form.categories().into_iter().flat_map(|(_, n)| n).collect();
    for name in reports::GRAPH_OPTIONS {
        assert!(names.iter().any(|n| n == name), "{name}");
    }
    for hidden in ["font_family", "dpi", "ratio", "spline", "nodesep"] {
        assert!(!names.iter().any(|n| n == hidden), "{hidden}");
        // Still in the menu, with its default, for the report.
        assert!(form.option(hidden).is_some(), "{hidden}");
    }
    let categories: Vec<String> = form.categories().into_iter().map(|(c, _)| c).collect();
    assert!(
        !categories.iter().any(|c| c == "Graphviz Options"),
        "{categories:?}"
    );
}

/// "Export as PDF…": the report on screen written as a PDF, for a text report, a drawn chart and a graph.
#[test]
fn a_report_is_exported_as_pdf() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-export");
    let db = example_db();
    let (handle, _, _) = person_with_family(&db);
    let active = Active {
        person: Some(handle),
        family: None,
    };
    for id in [
        "det_descendant_report",
        "ancestor_chart",
        "rel_graph",
        "family_group",
    ] {
        let mut form = ReportForm::open(
            &db,
            reports::report(id).unwrap(),
            &active,
            &options_file(&dir),
        )
        .unwrap();
        let file = dir.file(&format!("{id}.pdf"));
        let choice = reports::ExportChoice::of(&form);
        assert_eq!(choice.format, DocFormat::Pdf);
        form.export(&db, &choice, &file.to_string_lossy())
            .unwrap_or_else(|e| panic!("{id}: {e}"));
        let bytes = std::fs::read(&file).unwrap();
        assert!(bytes.starts_with(b"%PDF"), "{id}");
        assert!(bytes.len() > 1000, "{id}");
    }
}

/// The export from the screen: the file written and named under the heading.
#[gpui::test]
async fn the_screen_exports_its_report(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("reports-screen-export");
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(4000.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let options = options_file(&dir);
    view.update_in(&mut cx, |v, window, cx| {
        v.options_file = options.clone();
        v.open("ancestor_report", window, cx);
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("reports-export").is_some());
    let file = dir.file("out.pdf");
    view.update(&mut cx, |v, cx| v.export(file.clone(), false, cx));
    assert!(view.read_with(&cx, |v, _| v.exporting));
    cx.run_until_parked();
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));
    view.read_with(&cx, |v, _| {
        assert!(!v.exporting);
        assert_eq!(v.exported, Some(Ok(saga_model::path::text(&file))));
    });
    // The banner has a link that opens the file in the system's viewer.
    assert!(cx.debug_bounds("reports-open-exported").is_some());
}

/// The heading's buttons stay inside the heading: the description wraps, and the buttons go under it when there is no room beside it.
#[gpui::test]
async fn the_heading_buttons_stay_in_the_heading(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("reports-narrow");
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
    let width = 1400.;
    cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(900.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let options = options_file(&dir);
    view.update_in(&mut cx, |v, window, cx| {
        v.options_file = options.clone();
        // The longest description of the reports.
        v.open("family_group", window, cx);
    });
    cx.run_until_parked();
    for id in ["reports-reset", "reports-export"] {
        let bounds = cx.debug_bounds(id).unwrap();
        // Inside the heading, which is at most 820 wide.
        let heading = cx.debug_bounds("reports-heading").unwrap();
        assert!(
            bounds.right() <= heading.right(),
            "{id}: {bounds:?} {heading:?}"
        );
        assert!(bounds.right() <= gpui::px(width), "{id}: {bounds:?}");
    }
}

/// The texts of Saga's own options have their French translation; the names of the themes are the same in every language.
#[test]
fn the_chart_style_speaks_french() {
    use saga_reports::drawreport::chartstyle::CATEGORY;
    let po = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../saga-usecases/po/fr.po"
    ))
    .unwrap();
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let dir = TempDir::new("reports-chart-style");
    let mut texts = vec![CATEGORY.to_owned()];
    for pdata in reports::grouped().into_iter().flat_map(|g| g.reports) {
        let form = ReportForm::open(&db, pdata, &Active::default(), &options_file(&dir)).unwrap();
        for name in form.options.menu.get_option_names(CATEGORY) {
            let option = form.option(&name).unwrap();
            texts.push(option.get_label().to_owned());
            texts.push(option.get_help().to_owned());
            if name != "theme" && matches!(option.kind, OptionKind::EnumeratedList(_)) {
                texts.extend(option.get_items(false).iter().map(|(_, text)| text.clone()));
            }
        }
    }
    texts.sort();
    texts.dedup();
    let missing: Vec<&String> = texts
        .iter()
        .filter(|text| !po.contains(&format!("msgid \"{text}\"\nmsgstr \"")))
        .collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

/// The green, yellow and red lights of a drawing, its legend's included.
fn lights(drawing: &saga_reports::report::run::Drawing) -> [usize; 3] {
    use saga_chart::light::Light;
    use saga_chart::scene::Item;
    fn count(items: &[Item], found: &mut [usize; 3]) {
        for item in items {
            match item {
                Item::Path { fill: Some(f), .. } => {
                    for (n, light) in [Light::Green, Light::Yellow, Light::Red].iter().enumerate() {
                        found[n] += usize::from(f.color == light.color());
                    }
                }
                Item::Group { items, .. } => count(items, found),
                _ => {}
            }
        }
    }
    let scenes = match drawing {
        saga_reports::report::run::Drawing::Pages { scenes, .. } => scenes.clone(),
        chart => vec![chart.chart().unwrap()],
    };
    let mut found = [0; 3];
    for scene in &scenes {
        count(&scene.items, &mut found);
    }
    found
}

/// The civil status lights: an option of every drawn report that shows people, off by default, and of no text report; asked for, each person has the light the person list gives them.
#[test]
fn the_charts_show_the_civil_status_lights() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let dir = TempDir::new("reports-lights");
    let person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let active = Active {
        person: person.handle.clone(),
        family: None,
    };
    let mut with_lights = Vec::new();
    for pdata in reports::grouped().into_iter().flat_map(|g| g.reports) {
        let mut form = ReportForm::open(&db, pdata, &active, &options_file(&dir)).unwrap();
        if form.option("civil_lights").is_none() {
            continue;
        }
        with_lights.push(pdata.id);
        let menu = &mut form.options.menu;
        match pdata.id {
            "familylines_graph" => {
                menu.set_value("gidlist", PyValue::Str("I0044".into()));
            }
            // The descendants of the person rather than the whole tree.
            "rel_graph" | "timeline" => {
                menu.set_value("filter", PyValue::Int(1));
            }
            _ => {}
        }
        let paper = form.paper(&reports::ExportChoice::of(&form));
        let draw = |form: &ReportForm| {
            saga_reports::report::run::drawing(
                &db,
                pdata.reportclass,
                pdata.id,
                &form.options.menu,
                &paper,
                &reports::chart_texts(),
            )
            .unwrap()
            .unwrap()
        };
        assert_eq!(lights(&draw(&form)), [0; 3], "{}", pdata.id);
        form.options
            .menu
            .set_value("civil_lights", PyValue::Bool(true));
        let drawing = draw(&form);
        let found = lights(&drawing);
        // The legend's three lights, and someone's.
        assert!(
            found.iter().all(|n| *n >= 1) && found.iter().sum::<usize>() > 3,
            "{}: {found:?}",
            pdata.id
        );
        if let saga_reports::report::run::Drawing::Fan { chart, .. } = &drawing {
            let mut expected = [1; 3];
            for w in chart.wedges.iter().filter(|w| !w.id.is_empty()) {
                let (_, sourcing) = saga_app::person::sheet::model::list_extras(&db, &w.id);
                expected[match sourcing {
                    saga_app::person::sheet::model::Sourcing::Complete => 0,
                    saga_app::person::sheet::model::Sourcing::Partial => 1,
                    saga_app::person::sheet::model::Sourcing::None => 2,
                }] += 1;
            }
            assert_eq!(found, expected);
        }
    }
    with_lights.sort_unstable();
    assert_eq!(
        with_lights,
        [
            "ancestor_chart",
            "descend_chart",
            "family_descend_chart",
            "familylines_graph",
            "fan_chart",
            "hourglass_graph",
            "rel_graph",
            "timeline",
        ]
    );
}

/// A chart over a mosaic of sheets: Saga suggests a mosaic for each number of sheets, the chart enlarged to fill it; the export prints it over the sheets, with an assembly plan first.
#[test]
fn a_chart_fills_its_mosaic() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("reports-mosaic");
    let db = example_db();
    let (handle, _, _) = person_with_family(&db);
    let active = Active {
        person: Some(handle),
        family: None,
    };
    let pdata = reports::report("ancestor_chart").unwrap();
    assert!(reports::takes_mosaic(pdata));
    assert!(!reports::takes_mosaic(reports::report("calendar").unwrap()));
    let mut form = ReportForm::open(&db, pdata, &active, &options_file(&dir)).unwrap();
    let mut choice = reports::ExportChoice::of(&form);
    let layout = form.layout(&db, &choice).unwrap();
    assert_eq!(layout.suggestions.len(), reports::MAX_SHEETS);
    assert!(layout.preview.is_none());
    // More sheets, a larger chart; each suggestion fills a good part of its mosaic.
    let one = layout.suggestions[0];
    let four = layout.suggestions[3];
    assert_eq!(four.columns * four.rows, 4);
    assert!(four.scale > one.scale * 1.5, "{one:?} {four:?}");
    assert!(four.fill > 0.5, "{four:?}");
    choice.mosaic = Some(reports::mosaic_choice(&four));
    let layout = form.layout(&db, &choice).unwrap();
    let svg = layout.preview.expect("a preview");
    assert!(
        svg.starts_with("<svg") || svg.starts_with("<?xml"),
        "{}",
        &svg[..40]
    );
    let file = dir.file("poster.pdf");
    form.export(&db, &choice, &file.to_string_lossy()).unwrap();
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));
    let paper = form.paper(&choice);
    let drawing = saga_reports::report::run::drawing(
        &db,
        pdata.reportclass,
        pdata.id,
        &form.options.menu,
        &paper,
        &reports::chart_texts(),
    )
    .unwrap()
    .unwrap();
    let pages = saga_reports::report::run::pages(
        &drawing,
        &form.options.menu,
        &paper,
        choice.mosaic.as_ref(),
    );
    // The plan, then the sheets that show part of the chart.
    assert!((2..=5).contains(&pages.len()), "{}", pages.len());
    // A3 paper is remembered as the report's.
    choice.paper = "A3".to_owned();
    form.export(&db, &choice, &file.to_string_lossy()).unwrap();
    form.save().unwrap();
    let form = ReportForm::open(&db, pdata, &active, &options_file(&dir)).unwrap();
    assert_eq!(reports::ExportChoice::of(&form).paper, "A3");
}

/// The export card of a chart: the suggested mosaics, the preview of the chosen one, a click on another mosaic.
#[gpui::test]
async fn the_export_card_shows_the_mosaics(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("reports-card");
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(4000.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let options = options_file(&dir);
    view.update_in(&mut cx, |v, window, cx| {
        v.options_file = options.clone();
        v.open("descend_chart", window, cx);
    });
    // While the first preview is made, its room is already kept, with the word that it is being made.
    cx.run_until_parked();
    let room = cx
        .debug_bounds("export-preview")
        .expect("the preview's room");
    assert!(cx.debug_bounds("export-preview-computing").is_some());
    // The layout waits for a pause, then is made away from the window; then the preview of the first mosaic.
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    }
    view.read_with(&cx, |v, _| {
        let layout = v.layout.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(layout.suggestions.len(), reports::MAX_SHEETS);
        assert!(layout.preview.is_some());
        assert_eq!(
            v.choice.as_ref().unwrap().mosaic.as_ref().unwrap().columns,
            1
        );
    });
    // Made: the same room, without the word.
    let made = cx.debug_bounds("export-preview").unwrap();
    assert_eq!((made.origin, made.size), (room.origin, room.size));
    assert!(cx.debug_bounds("export-preview-computing").is_none());
    assert!(cx.debug_bounds("export-format-svg").is_some());
    // The mosaics are in a drop-down, closed until it is clicked.
    assert!(cx.debug_bounds("export-mosaic-item-3").is_none());
    let menu = cx
        .debug_bounds("export-mosaic")
        .expect("the drop-down of the mosaics");
    cx.simulate_click(menu.center(), Modifiers::none());
    let item = cx
        .debug_bounds("export-mosaic-item-3")
        .expect("the 4-sheet mosaic");
    cx.simulate_click(item.center(), Modifiers::none());
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    }
    view.read_with(&cx, |v, _| {
        let mosaic = v.choice.as_ref().unwrap().mosaic.clone().unwrap();
        assert_eq!(mosaic.columns * mosaic.rows, 4);
        assert!(!v.laying_out);
    });
    // A column more, by hand.
    let more = cx
        .debug_bounds("mosaic-columns-more")
        .expect("the + of the columns");
    cx.simulate_click(more.center(), Modifiers::none());
    view.read_with(&cx, |v, _| {
        let mosaic = v.choice.as_ref().unwrap().mosaic.clone().unwrap();
        assert_eq!(mosaic.columns * mosaic.rows, 4 + mosaic.rows);
    });
    // A text report has no mosaic, but an orientation.
    view.update_in(&mut cx, |v, window, cx| v.open("family_group", window, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("export-mosaic").is_none());
    assert!(cx.debug_bounds("export-format-txt").is_some());
}

/// A workspace on the example tree, in a large window.
async fn workspace_on_example(
    cx: &mut TestAppContext,
    name: &str,
) -> (
    gpui::Entity<Workspace>,
    VisualTestContext,
    TempDir,
    gpui::Entity<saga_app::reports::view::ReportsView>,
) {
    init(cx);
    let dir = TempDir::new(name);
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
    cx.simulate_resize(gpui::size(gpui::px(1600.), gpui::px(2000.)));
    let tree = session::open_tree(&path, false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    let view = workspace.read_with(&cx, |ws, _| ws.reports_view().clone());
    let options = options_file(&dir);
    view.update(&mut cx, |v, _| {
        v.options_file = options;
        // A test never opens the print dialog of the computer it runs on.
        v.printer = |_| false;
    });
    (workspace, cx, dir, view)
}

/// "Print…": the report written as a PDF in the temporary folder, to open in the system's viewer, and said so.
#[gpui::test]
async fn print_writes_a_pdf_to_open(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, view) = workspace_on_example(cx, "reports-print").await;
    // The test's system has no print dialog: the PDF viewer.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    view.update_in(&mut cx, |v, window, cx| v.open("family_group", window, cx));
    cx.run_until_parked();
    let print = cx.debug_bounds("reports-print").expect("Print…");
    cx.simulate_click(print.center(), Modifiers::none());
    cx.run_until_parked();
    let file = view.read_with(&cx, |v, _| {
        assert!(v.printed);
        v.exported.clone().unwrap().unwrap()
    });
    let file = std::path::PathBuf::from(file);
    assert!(
        file.starts_with(std::env::temp_dir().join("saga-print")),
        "{file:?}"
    );
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));
    // Its text is a PDF even when the export's format is another.
    view.update(&mut cx, |v, cx| v.choose(|c| c.format = DocFormat::Txt, cx));
    let _ = std::fs::remove_file(&file);
    cx.simulate_click(print.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(std::fs::read(&file).unwrap().starts_with(b"%PDF"));
}

/// With a print dialog, it is opened on the PDF, and nothing is left to say once it closes.
#[gpui::test]
async fn print_opens_the_dialog_of_the_system(cx: &mut TestAppContext) {
    static PRINTED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());
    let (workspace, mut cx, _dir, view) = workspace_on_example(cx, "reports-dialog").await;
    view.update(&mut cx, |v, _| {
        v.printer = |path| {
            assert!(std::fs::read(path).unwrap().starts_with(b"%PDF"));
            PRINTED.lock().unwrap().push(path.to_owned());
            true
        }
    });
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    view.update_in(&mut cx, |v, window, cx| v.open("summary", window, cx));
    cx.run_until_parked();
    let print = cx.debug_bounds("reports-print").expect("Print…");
    cx.simulate_click(print.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(PRINTED.lock().unwrap().len(), 1);
    view.read_with(&cx, |v, _| {
        assert!(!v.printing);
        assert!(v.exported.is_none(), "{:?}", v.exported);
    });
}

/// "Reports" on a person's sheet: the list of reports, the next report opening on that person.
#[gpui::test]
async fn the_sheet_opens_the_reports_on_its_person(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, view) = workspace_on_example(cx, "reports-sheet").await;
    // A report left open on someone else.
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    view.update_in(&mut cx, |v, window, cx| {
        v.open("ancestor_chart", window, cx)
    });
    let (handle, saga_id) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
        (
            person.handle.clone().unwrap(),
            person.saga_id.clone().unwrap(),
        )
    });
    workspace.update(&mut cx, |ws, cx| {
        ws.select(&handle, cx);
        ws.set_section(Section::Person, cx);
    });
    cx.run_until_parked();
    let more = cx.debug_bounds("sheet-more").expect("•••");
    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    let reports = cx.debug_bounds("sheet-reports").expect("Reports");
    cx.simulate_click(reports.center(), Modifiers::none());
    cx.run_until_parked();
    workspace.read_with(&cx, |ws, _| assert_eq!(ws.section(), Section::Reports));
    view.read_with(&cx, |v, _| assert_eq!(v.screen, None));
    view.update_in(&mut cx, |v, window, cx| {
        v.open("ancestor_chart", window, cx)
    });
    view.read_with(&cx, |v, _| {
        let pid = v
            .form
            .as_ref()
            .unwrap()
            .option("pid")
            .unwrap()
            .get_value()
            .py_str();
        assert_eq!(pid, saga_id);
    });
}

/// "Print this tree…" in the Tree view: the ancestor chart of the tree's centre person, over the tree's generations.
#[gpui::test]
async fn the_tree_prints_as_an_ancestor_chart(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, view) = workspace_on_example(cx, "reports-tree").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Tree, cx));
    cx.run_until_parked();
    let print = cx.debug_bounds("tree-print").expect("Print this tree…");
    cx.simulate_click(print.center(), Modifiers::none());
    cx.run_until_parked();
    let generations = workspace.read_with(&cx, |ws, _| {
        assert_eq!(ws.section(), Section::Reports);
        ws.generations() as i64
    });
    view.read_with(&cx, |v, _| {
        assert_eq!(v.screen, Some("ancestor_chart"));
        let maxgen = v
            .form
            .as_ref()
            .unwrap()
            .option("maxgen")
            .unwrap()
            .get_value()
            .clone();
        assert!(maxgen.py_eq(&PyValue::Int(generations)), "{maxgen:?}");
    });
}

/// A chart is not written before its mosaic is chosen: Print does nothing until the suggestions come, then writes the chart on its mosaic.
#[gpui::test]
async fn a_chart_waits_for_its_mosaic(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir, view) = workspace_on_example(cx, "reports-wait").await;
    workspace.update(&mut cx, |ws, cx| ws.set_section(Section::Reports, cx));
    view.update_in(&mut cx, |v, window, cx| {
        v.open("ancestor_chart", window, cx)
    });
    view.update(&mut cx, |v, cx| {
        assert!(!v.ready());
        v.print(cx);
        assert!(!v.exporting && v.exported.is_none());
    });
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(400));
        cx.run_until_parked();
    }
    view.update(&mut cx, |v, cx| {
        assert!(v.ready());
        v.print(cx);
        assert!(v.exporting);
    });
    cx.run_until_parked();
    view.read_with(&cx, |v, _| {
        assert!(
            matches!(v.exported, Some(Ok(_))),
            "{:?} {}",
            v.exported,
            v.exporting
        )
    });
}
