//! "Search on other sites…" (`saga_app::search::web_search`, `saga_app::search::web_search_sites`), headless: the menu of the sheet, the panel, what leaves for the browser, and the sites in the preferences.

mod common;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::preferences::panels::Panel;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_calc::websearch::registers::all;
use saga_calc::websearch::store::Store;
use saga_calc::websearch::{Field, Scope, searchable};

fn click(cx: &mut VisualTestContext, id: &str) {
    let point = bounds(cx, id).expect(id).center();
    cx.simulate_click(point, Modifiers::none());
    cx.run_until_parked();
}

fn bounds(cx: &mut VisualTestContext, id: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.debug_bounds(Box::leak(id.to_owned().into_boxed_str()))
}

/// The example tree on its home person, born in 1855 and dead in 1911; the sites are kept in the test's directory.
async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let dir = TempDir::new(tag);
    let path = example_saga(&dir.file("example.saga"));
    let window = cx
        .update(|cx| {
            let size = gpui::size(gpui::px(1440.), gpui::px(6000.));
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
    let tree = session::open_tree(&path, false).unwrap();
    let sites = dir.file("web-search");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.web_search_dir = sites;
        ws.set_tree(tree, window, cx);
    });
    cx.run_until_parked();
    (workspace, cx, dir)
}

fn type_in(cx: &mut VisualTestContext, ws: &Entity<Workspace>, field: Field, text: &str) {
    let text = text.to_owned();
    ws.update_in(cx, |ws, window, cx| {
        let state = ws.web_search().unwrap().read(cx).input(field).unwrap();
        state
            .clone()
            .update(cx, |state, cx| state.set_value(text, window, cx));
    });
    cx.run_until_parked();
}

#[gpui::test]
async fn a_person_is_searched_from_the_menu(cx: &mut TestAppContext) {
    let (ws, mut cx, dir) = open(cx, "web-search").await;
    let person = ws.read_with(&cx, |ws, _| ws.sheet().unwrap().card.handle.clone());
    click(&mut cx, "sheet-more");
    click(&mut cx, "sheet-web-search");
    assert!(bounds(&mut cx, "sheet-web-search").is_none());
    let query = ws.read_with(&cx, |ws, cx| {
        let panel = ws.web_search().unwrap().read(cx);
        panel.query(cx)
    });
    assert_eq!(query.scope, Scope::Life);
    assert_eq!((query.from.as_str(), query.to.as_str()), ("1855", "1911"));
    assert_eq!(cx.opened_url(), None);

    // Filae comes after the page of FamilySearch, which needs an identifier the person has not: a line says so.
    assert!(bounds(&mut cx, "web-search-site0").is_none());
    assert!(bounds(&mut cx, "web-search-missing").is_some());
    type_in(&mut cx, &ws, Field::Given, "");
    type_in(&mut cx, &ws, Field::Surname, "Moreau");
    type_in(&mut cx, &ws, Field::To, "");
    click(&mut cx, "web-search-open1");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://www.filae.com/search?ln=Moreau&sy=1855")
    );
    let store = Store::open(&dir.file("web-search")).unwrap();
    assert!(store.opened(&person, "Filae").is_some());

    // Each of Saga's sites that can be searched by name is there: Filae, Geneanet, FamilySearch, Retronews and Gallica.
    for i in 1..=5 {
        assert!(bounds(&mut cx, &format!("web-search-site{i}")).is_some());
    }
    // The years are those around the birth.
    click(&mut cx, "web-search-open3");
    let opened = cx.opened_url().unwrap();
    assert!(
        opened
            .starts_with("https://www.familysearch.org/en/search/record/results?q.surname=Moreau&"),
        "{opened}"
    );
    assert!(
        opened.ends_with("q.birthLikeDate.from=1853&q.birthLikeDate.to=1857"),
        "{opened}"
    );
    // Gallica takes no search from elsewhere: the name is copied for it alone.
    assert!(bounds(&mut cx, "web-search-copy4").is_none());
    click(&mut cx, "web-search-copy5");
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("Moreau"));
    click(&mut cx, "web-search-open5");
    assert_eq!(cx.opened_url().as_deref(), Some("https://gallica.bnf.fr/"));

    click(&mut cx, "web-search-close");
    assert!(ws.read_with(&cx, |ws, _| ws.web_search().is_none()));
}

#[gpui::test]
async fn an_event_without_a_source_is_searched(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "web-search-event").await;
    let (at, handle) = ws.read_with(&cx, |ws, _| {
        let events = &ws.sheet().unwrap().events;
        let at = events
            .iter()
            .position(|e| e.citations.is_empty() && e.role.is_none())
            .expect("an event without a source");
        (at, events[at].handle.clone())
    });
    click(&mut cx, &format!("ev{at}-search"));
    ws.read_with(&cx, |ws, cx| {
        let panel = ws.web_search().unwrap().read(cx);
        assert_ne!(panel.query(cx).scope, Scope::Life);
        assert_eq!(panel.event(), Some(handle.as_str()));
    });
    assert!(bounds(&mut cx, "web-search-reminder").is_some());
    // Back to the whole life, with the names as typed.
    type_in(&mut cx, &ws, Field::Surname, "Moreau");
    click(&mut cx, "web-search-scope0");
    let query = ws.read_with(&cx, |ws, cx| ws.web_search().unwrap().read(cx).query(cx));
    assert_eq!(query.scope, Scope::Life);
    assert_eq!(
        (query.surname.as_str(), query.from.as_str()),
        ("Moreau", "1855")
    );
}

#[gpui::test]
async fn the_living_have_no_search(cx: &mut TestAppContext) {
    let (ws, mut cx, _dir) = open(cx, "web-search-living").await;
    let living = ws.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_person_handles()
            .into_iter()
            .find(|h| !searchable(db, &db.get_person_from_handle(h).unwrap()))
            .expect("someone who may be alive")
    });
    ws.update(&mut cx, |ws, cx| ws.select(&living, cx));
    cx.run_until_parked();
    click(&mut cx, "sheet-more");
    assert!(bounds(&mut cx, "sheet-relationship").is_some());
    assert!(bounds(&mut cx, "sheet-web-search").is_none());
    ws.update_in(&mut cx, |ws, window, cx| {
        ws.open_web_search(&living, None, window, cx)
    });
    assert!(ws.read_with(&cx, |ws, _| ws.web_search().is_none()));
}

#[gpui::test]
async fn the_address_of_archives_is_changed_in_the_preferences(cx: &mut TestAppContext) {
    let (ws, mut cx, dir) = open(cx, "web-search-archives").await;
    click(&mut cx, "sheet-more");
    click(&mut cx, "sheet-web-search");
    click(&mut cx, "web-search-choose");
    click(&mut cx, "pref-page-archives");
    let panel = ws.read_with(&cx, |ws, cx| {
        let preferences = ws.preferences().unwrap().read(cx);
        assert_eq!(preferences.panel, Panel::Archives);
        preferences.archives.clone()
    });
    assert!(bounds(&mut cx, "archives-02").is_some());
    let set = |cx: &mut VisualTestContext, form: bool, text: &str| {
        let text = text.to_owned();
        panel.update_in(cx, |panel, window, cx| {
            let input = if form {
                panel.form_input().unwrap()
            } else {
                panel.filter()
            };
            input
                .clone()
                .update(cx, |state, cx| state.set_value(text, window, cx));
        });
        cx.run_until_parked();
    };
    set(&mut cx, false, "vendee");
    assert!(bounds(&mut cx, "archives-02").is_none());
    assert!(bounds(&mut cx, "archives-85").is_some());

    // Refused, then kept with a key.
    let address = |dir: &TempDir| {
        let vendee = all().find(|r| r.code == "85").unwrap();
        let store = Store::open(&dir.file("web-search")).unwrap();
        (store.registers_of(vendee).url, vendee.url.clone())
    };
    click(&mut cx, "archives-edit-85");
    assert!(bounds(&mut cx, "archives-reset").is_none());
    set(&mut cx, true, "vendee.example/?c=");
    click(&mut cx, "archives-save");
    assert!(bounds(&mut cx, "archives-form-error").is_some());
    set(&mut cx, true, "https://vendee.example/?c=");
    click(&mut cx, "archives-key-place");
    click(&mut cx, "archives-save");
    assert!(bounds(&mut cx, "archives-form").is_none());
    assert_eq!(address(&dir).0, "https://vendee.example/?c=%(place)s");

    // The archives are not proposed any more; the page of the sites, read before, does not undo it.
    click(&mut cx, "archives-proposed");
    click(&mut cx, "pref-page-sites");
    click(&mut cx, "search-site1");
    let store = Store::open(&dir.file("web-search")).unwrap();
    assert!(!store.registers && !store.sites[1].enabled);
    assert_eq!(address(&dir).0, "https://vendee.example/?c=%(place)s");

    click(&mut cx, "pref-page-archives");
    click(&mut cx, "archives-edit-85");
    click(&mut cx, "archives-reset");
    let (now, saga) = address(&dir);
    assert_eq!(now, saga);
}

#[gpui::test]
async fn the_sites_are_chosen_in_the_preferences(cx: &mut TestAppContext) {
    let (ws, mut cx, dir) = open(cx, "web-search-sites").await;
    click(&mut cx, "sheet-more");
    click(&mut cx, "sheet-web-search");
    click(&mut cx, "web-search-choose");
    let panel = ws.read_with(&cx, |ws, cx| {
        assert!(ws.web_search().is_none());
        let preferences = ws.preferences().unwrap().read(cx);
        assert_eq!(preferences.panel, Panel::Sites);
        preferences.sites.clone()
    });
    // Filae is not proposed any more.
    click(&mut cx, "search-site1");
    let store = |dir: &TempDir| Store::open(&dir.file("web-search")).unwrap();
    assert!(!store(&dir).sites[1].enabled);

    // A site of the user: refused, then kept.
    click(&mut cx, "search-sites-add");
    let fill = |cx: &mut VisualTestContext, name: &str, url: &str| {
        let (name, url) = (name.to_owned(), url.to_owned());
        panel.update_in(cx, |panel, window, cx| {
            let (n, u) = panel.form_inputs().unwrap();
            let (n, u) = (n.clone(), u.clone());
            n.update(cx, |state, cx| state.set_value(name, window, cx));
            u.update(cx, |state, cx| state.set_value(url, window, cx));
        });
        cx.run_until_parked();
    };
    fill(&mut cx, "Circle", "circle.example/?q=");
    click(&mut cx, "search-site-save");
    assert!(bounds(&mut cx, "search-site-error").is_some());
    fill(&mut cx, "Circle", "https://circle.example/?q=");
    click(&mut cx, "search-site-key-surname");
    click(&mut cx, "search-site-save");
    assert!(bounds(&mut cx, "search-site-form").is_none());
    let kept = store(&dir);
    let last = kept.sites.last().unwrap();
    assert!(last.mine);
    assert_eq!(last.url, "https://circle.example/?q=%(surname)s");

    // Then changed, and taken off.
    let at = kept.sites.len() - 1;
    click(&mut cx, &format!("search-site-edit{at}"));
    click(&mut cx, "search-site-key-birth_year");
    click(&mut cx, "search-site-save");
    assert_eq!(
        store(&dir).sites[at].url,
        "https://circle.example/?q=%(surname)s%(birth_year)s"
    );
    click(&mut cx, &format!("search-site-edit{at}"));
    click(&mut cx, "search-site-remove");
    assert_eq!(store(&dir).sites.len(), at);

    // A list of WebSearch.
    let list = dir.file("list.csv");
    std::fs::write(
        &list,
        "Navigation type,Title,Is enabled,URL,Comment\nPeople,More,1,https://more.example/?n=%(surname)s,\nNotes,Other,1,https://o.example/,\n",
    )
    .unwrap();
    panel.update(&mut cx, |panel, cx| panel.import(&list, cx));
    cx.run_until_parked();
    assert_eq!(store(&dir).sites.last().unwrap().name, "More");
}
