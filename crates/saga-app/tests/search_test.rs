//! The ⌘K search (`saga_app::search::model`, `saga_app::search::view`) on example.gramps: the index and its queries, then the search screen in the main window.

mod common;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, TestAppContext, VisualTestContext};
use saga_app::i18n::fold;
use saga_app::search::model::{
    Kind, RuleKind, SaveError, SearchIndex, SearchRule, apply_rules, save_filter,
};
use saga_app::search::view::SearchPanel;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_app::shell::section::Section;
use saga_calc::filters::FilterList;

fn index() -> SearchIndex {
    saga_app::i18n::init_language("en_US");
    SearchIndex::build(&example_db())
}

#[test]
fn fold_drops_case_and_accents() {
    assert_eq!(fold("Lanvézec"), "lanvezec");
    assert_eq!(fold("ŒUVRE Größe"), "oeuvre grosse");
    assert_eq!(fold("Zieliński"), "zielinski");
}

#[test]
fn every_object_is_indexed() {
    let db = example_db();
    let index = index();
    let count = |kind: Kind| index.entries.iter().filter(|e| e.kind == kind).count();
    assert_eq!(count(Kind::Person), db.get_number_of_people());
    assert_eq!(count(Kind::Family), db.get_number_of_families());
    assert_eq!(count(Kind::Event), db.get_number_of_events());
    assert_eq!(count(Kind::Place), db.get_number_of_places());
    assert_eq!(count(Kind::Source), db.get_number_of_sources());
    assert_eq!(count(Kind::Note), db.get_number_of_notes());
}

#[test]
fn a_saga_id_goes_to_its_object() {
    let index = index();
    let results = index.search("i0044", &Kind::ALL, false, 50);
    let entry = &index.entries[results.id.expect("I0044 is a person's ID")];
    assert_eq!(entry.kind, Kind::Person);
    assert_eq!(entry.saga_id, "I0044");
    assert!(index.by_saga_id("I0044").is_some());
    assert!(index.search("garner", &Kind::ALL, false, 50).id.is_none());
}

#[test]
fn words_all_match_and_groups_count() {
    let index = index();
    let results = index.search("garner", &Kind::ALL, false, 3);
    // Grouped by kind, in the order of Kind::ALL, each kept to the limit and counted in full.
    let kinds: Vec<Kind> = results.groups.iter().map(|g| g.kind).collect();
    let mut sorted = kinds.clone();
    sorted.sort();
    assert_eq!(kinds, sorted);
    let people = &results.groups[0];
    assert_eq!(people.kind, Kind::Person);
    assert_eq!(people.hits.len(), 3);
    assert!(people.count > 3);
    assert_eq!(results.count(Kind::Person), people.count);
    // Accents do not matter.
    assert_eq!(
        index.search("gärner", &Kind::ALL, false, 3).total(),
        results.total()
    );
    // A second word narrows the results.
    let narrower = index.search("garner lewis", &Kind::ALL, false, 3);
    assert!(narrower.total() > 0 && narrower.total() < results.total());
    assert_eq!(index.search("garner zzzz", &Kind::ALL, false, 3).total(), 0);
    // The kinds kept.
    let only = index.search("garner", &[Kind::Family], false, 3);
    assert_eq!(only.groups.len(), 1);
    assert_eq!(only.count(Kind::Family), results.count(Kind::Family));
}

#[test]
fn a_star_matches_the_start_of_a_word() {
    let index = index();
    let results = index.search("garner 18*", &[Kind::Person], false, 200);
    assert!(results.total() > 0);
    for hit in &results.groups[0].hits {
        let entry = &index.entries[hit.entry];
        // Born, died or living in the 1800s: the reason names the event, and its year is 18xx.
        let year = hit.why.rsplit(", ").next().unwrap_or_default();
        assert!(
            year.starts_with("18"),
            "{} matched by {:?}",
            entry.label,
            hit.why
        );
    }
}

#[test]
fn sounds_like_matches_names_by_soundex() {
    let index = index();
    assert_eq!(index.search("garnar", &[Kind::Person], false, 3).total(), 0);
    let by_sound = index.search("garnar", &[Kind::Person], true, 500);
    let exact = index.search("garner", &[Kind::Person], false, 500);
    assert!(by_sound.total() >= exact.total());
    let labels: Vec<&str> = by_sound.groups[0]
        .hits
        .iter()
        .map(|h| index.entries[h.entry].label.as_str())
        .collect();
    assert!(labels.iter().any(|l| l.starts_with("Garner")));
}

#[test]
fn rules_keep_people() {
    let db = example_db();
    let index = index();
    let name = SearchRule::new(RuleKind::Name, "Garner", "");
    let place = SearchRule::new(RuleKind::Place, "Gainesville", "");
    let dates = SearchRule::new(RuleKind::Dates, "1899", "1800");
    assert_eq!(dates.label(), "Date between 1800 and 1899");
    assert!(!SearchRule::new(RuleKind::Dates, "1800", "").is_complete());
    let by_name = apply_rules(&db, std::slice::from_ref(&name)).unwrap();
    let by_place = apply_rules(&db, std::slice::from_ref(&place)).unwrap();
    let by_dates = apply_rules(&db, std::slice::from_ref(&dates)).unwrap();
    assert!(!by_name.is_empty() && !by_place.is_empty() && !by_dates.is_empty());
    // SearchName looks at every name of the person, as the index does.
    let text = index.search("garner", &[Kind::Person], false, 10_000);
    assert_eq!(by_name.len(), text.total());
    // The rules of the bar must all match.
    let both = apply_rules(&db, &[name.clone(), dates.clone()]).unwrap();
    let expected: std::collections::HashSet<_> = by_name.intersection(&by_dates).cloned().collect();
    assert_eq!(both, expected);
    // An empty query lists the people the rules keep, and only people.
    let results = index.search_with("", &Kind::ALL, false, 5, Some(&both));
    assert_eq!(results.groups.len(), 1);
    assert_eq!(results.count(Kind::Person), both.len());
    // A query narrows them.
    let narrowed = index.search_with("lewis", &Kind::ALL, false, 5, Some(&both));
    assert!(narrowed.count(Kind::Person) <= both.len());
}

#[test]
fn rules_saved_as_a_custom_filter() {
    saga_app::i18n::init_language("en_US");
    let dir = TempDir::new("search-filter");
    let file = dir.file("custom_filters.xml");
    let file = file.to_str().unwrap();
    let rules = [
        SearchRule::new(RuleKind::Name, "Garner", ""),
        SearchRule::new(RuleKind::Place, "Gainesville", ""),
        SearchRule::new(RuleKind::Dates, "1800", "1899"),
    ];
    let list = FilterList::new(file);
    save_filter(&list, "Garners", &rules).unwrap();
    assert!(matches!(
        save_filter(&list, "Garners", &rules),
        Err(SaveError::Exists)
    ));
    assert!(matches!(
        save_filter(&list, " ", &rules),
        Err(SaveError::NoName)
    ));
    let read = FilterList::new(file);
    read.load().unwrap();
    let filter = read.find("Person", "Garners").expect("saved");
    let classes: Vec<&str> = filter
        .get_rules()
        .iter()
        .map(|r| r.base().class().class_name)
        .collect();
    assert_eq!(classes, ["SearchName", "HasEvent", "HasEvent"]);
    assert_eq!(filter.get_logical_op(), "and");
    assert_eq!(
        filter.get_rules()[2].base().list()[1],
        "between 1800 and 1899"
    );
    // The saved filter keeps the same people.
    let db = example_db();
    let saved: std::collections::HashSet<_> = filter
        .apply(&db, None, false)
        .unwrap()
        .into_iter()
        .collect();
    assert_eq!(saved, apply_rules(&db, &rules).unwrap());
}

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

#[gpui::test]
async fn search_screen(cx: &mut TestAppContext) {
    init(cx);
    let dir = TempDir::new("search-screen");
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
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_tree(tree, window, cx);
        ws.index_now(cx);
        ws.open_search(window, cx);
    });
    assert_eq!(
        workspace.read_with(&cx, |ws, _| ws.section()),
        Section::Search
    );
    let panel = workspace.read_with(&cx, |ws, _| ws.search_panel().clone());
    let panel_do =
        |cx: &mut VisualTestContext,
         f: &dyn Fn(&mut SearchPanel, &mut gpui::Window, &mut gpui::Context<SearchPanel>)| {
            panel.update_in(cx, |p, window, cx| f(p, window, cx));
        };

    // A Gramps ID, then Enter: the person's sheet.
    panel_do(&mut cx, &|p, window, cx| p.set_query("I0044", window, cx));
    assert!(panel.read_with(&cx, |p, _| p.results.id.is_some()));
    panel_do(&mut cx, &|p, _, cx| p.open_first(cx));
    cx.run_until_parked();
    let (section, selected) = workspace.read_with(&cx, |ws, _| {
        (ws.section(), ws.selected().map(str::to_owned))
    });
    assert_eq!(section, Section::Person);
    let person = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .get_person_from_handle(selected.as_deref().unwrap())
            .unwrap()
    });
    assert_eq!(person.saga_id.as_deref(), Some("I0044"));

    // Free text, the type list, and the preview of a family.
    workspace.update_in(&mut cx, |ws, window, cx| ws.open_search(window, cx));
    panel_do(&mut cx, &|p, window, cx| p.set_query("garner", window, cx));
    let (families, handle) = panel.read_with(&cx, |p, _| {
        let group = p
            .results
            .groups
            .iter()
            .find(|g| g.kind == Kind::Family)
            .unwrap();
        (
            group.count,
            p.entry(group.hits[0].entry).unwrap().handle.clone(),
        )
    });
    assert!(families > 0);
    panel_do(&mut cx, &|p, _, cx| p.toggle_kind(Kind::Family, cx));
    assert_eq!(
        panel.read_with(&cx, |p, _| p.results.count(Kind::Family)),
        0
    );
    panel_do(&mut cx, &|p, _, cx| p.toggle_kind(Kind::Family, cx));
    let family = handle.clone();
    panel_do(&mut cx, &move |p, _, cx| {
        p.select(Kind::Family, family.clone(), cx)
    });
    cx.run_until_parked();
    let preview = panel.read_with(&cx, |p, _| p.preview().cloned()).unwrap();
    assert_eq!(preview.kind, Some(Kind::Family));
    assert!(preview.title.contains('⚭'), "{}", preview.title);
    assert!(preview.title.contains("Garner"), "{}", preview.title);

    // A place opens its editor.
    panel_do(&mut cx, &|p, window, cx| {
        p.set_query("gainesville", window, cx)
    });
    let place = panel.read_with(&cx, |p, _| {
        let group = p
            .results
            .groups
            .iter()
            .find(|g| g.kind == Kind::Place)
            .unwrap();
        p.entry(group.hits[0].entry).unwrap().handle.clone()
    });
    panel_do(&mut cx, &move |_, _, cx| {
        cx.emit(saga_app::search::view::SearchEvent::Open(
            Kind::Place,
            place.clone(),
        ))
    });
    cx.run_until_parked();
    assert!(workspace.read_with(&cx, |ws, _| matches!(
        ws.editor(),
        Some(OpenEditor::Record(_))
    )));

    // The rule bar: + Rule, a name; the people are those the rule keeps.
    panel_do(&mut cx, &|p, window, cx| {
        p.set_query("", window, cx);
        p.start_rule(RuleKind::Name, window, cx);
        p.set_rule_fields("Garner", "", window, cx);
        p.confirm_rule(cx);
    });
    assert!(panel.read_with(&cx, |p, _| p.applying() && p.adding.is_none()));
    workspace.update_in(&mut cx, |ws, _, cx| ws.apply_rules_now(cx));
    let expected = workspace.read_with(&cx, |ws, cx| {
        let rules = ws.search_panel().read(cx).rules.clone();
        apply_rules(&ws.tree().unwrap().db, &rules).unwrap().len()
    });
    let (applying, people, groups) = panel.read_with(&cx, |p, _| {
        (
            p.applying(),
            p.results.count(Kind::Person),
            p.results.groups.len(),
        )
    });
    assert!(!applying);
    assert_eq!((people, groups), (expected, 1));
    panel_do(&mut cx, &|p, _, cx| p.remove_rule(0, cx));
    assert!(panel.read_with(&cx, |p, _| p.rules.is_empty() && p.results.total() == 0));
}
