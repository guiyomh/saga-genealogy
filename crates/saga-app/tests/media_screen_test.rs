//! The media screen (a Saga addition, `port/notes.md`, M9), on an invented family: the groups of the grid, the tags as filters, the panel of a media and of several ticked, the images on the web, the viewer that goes from one to the next.

mod common;

use std::path::PathBuf;
use std::sync::Arc;

use common::TempDir;
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use saga_app::media::media_list::{BY_YEAR, NOT_ATTACHED, TO_FETCH};
use saga_app::records::list::state::{GridLine, UNTAGGED};
use saga_app::records::list::view::{ListEvent, ListView};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::section::Section;
use saga_calc::tool::recordimage::ImageError;
use saga_date::date::Date;
use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_usecases::tag_media::tag_media;

const WEB: &str = "http://127.0.0.1:1/portrait.jpg";

/// Two people: Louis Moreau, with a photo of 1871 and one of 1875, and Anne Albran, with one on the web; and a letter of nobody.
fn tree(dir: &TempDir) -> PathBuf {
    let path = dir.file("tree.saga");
    let photos = dir.file("photos");
    std::fs::create_dir_all(&photos).unwrap();
    for (name, red) in [("one.png", 200), ("two.png", 90)] {
        image::RgbImage::from_pixel(40, 30, image::Rgb([red, 60, 30]))
            .save(photos.join(name))
            .unwrap();
    }
    std::fs::write(photos.join("letter.pdf"), "%PDF").unwrap();
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&photos.to_string_lossy()));
    let mut add = |path: &str, mime: &str, year: i64| {
        let mut media = Media::new();
        media.path = path.to_owned();
        media.mime = mime.to_owned();
        if year != 0 {
            media.set_date_object(Date::from_ymd(year, 0, 0));
        }
        db.with_txn::<_, DbError>("media", |db, trans| db.add_media(&mut media, trans, true))
            .unwrap()
    };
    let one = add("one.png", "image/png", 1871);
    let two = add("two.png", "image/png", 1875);
    let web = add(WEB, "inconnu", 0);
    add("letter.pdf", "application/pdf", 0);
    for (first, last, media) in [
        ("Louis", "Moreau", vec![&one, &two]),
        ("Anne", "Albran", vec![&web]),
    ] {
        let mut person = Person::new();
        person.primary_name.first_name = first.to_owned();
        let mut surname = Surname::new();
        surname.surname = last.to_owned();
        person.primary_name.surname_list = vec![surname];
        for media in media {
            let mut media_ref = MediaRef::new();
            media_ref.r#ref = Some(media.clone());
            person.media_list.push(media_ref);
        }
        db.with_txn::<_, DbError>("person", |db, trans| {
            db.add_person(&mut person, trans, true)
        })
        .unwrap();
    }
    tag_media(&mut db, &[one], "Portrait", true).unwrap();
    db.close().unwrap();
    path
}

/// The media screen of [`tree`]; the network answers that the image is refused.
async fn screen(
    cx: &mut TestAppContext,
    dir: &TempDir,
) -> (Entity<Workspace>, Entity<ListView>, VisualTestContext) {
    cx.update(gpui_component::init);
    saga_app::i18n::init_language("en_US");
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
    let opened = session::open_tree(&tree(dir), false).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.web_request = Arc::new(|_| Err(ImageError::Refused(403)));
        ws.set_tree(opened, window, cx);
        ws.set_section(Section::Media, cx);
    });
    cx.run_until_parked();
    let view = workspace.read_with(&cx, |ws, _| ws.list(Section::Media).unwrap().clone());
    (workspace, view, cx)
}

fn click(at: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(at).unwrap_or_else(|| panic!("no {at}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

/// The names of the cards shown.
fn names(view: &Entity<ListView>, cx: &VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, _| {
        let rows = v.state.visible.iter().map(|&i| &v.state.rows[i]);
        rows.map(|r| r.card.as_ref().unwrap().name.clone())
            .collect()
    })
}

fn handle(path: &str, workspace: &Entity<Workspace>, cx: &VisualTestContext) -> String {
    workspace.read_with(cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let mut all = db.iter_media().filter_map(Result::ok);
        all.find(|m| m.path == path).unwrap().handle.unwrap()
    })
}

fn headings(view: &Entity<ListView>, cx: &VisualTestContext) -> Vec<(String, usize)> {
    let lines = view.read_with(cx, |v, _| v.state.grid_lines(1));
    let lines = lines.into_iter().filter_map(|line| match line {
        GridLine::Heading(title, count) => Some((title, count)),
        GridLine::Cards(_) => None,
    });
    lines.collect()
}

#[gpui::test]
async fn the_grid_has_groups_and_filters(cx: &mut TestAppContext) {
    let dir = TempDir::new("media-screen-groups");
    let (_, view, mut cx) = screen(cx, &dir).await;
    let group = |title: &str, count| (title.to_owned(), count);
    assert_eq!(
        headings(&view, &cx),
        [
            group("ALBRAN", 1),
            group("MOREAU", 2),
            group("Without a surname", 1)
        ]
    );
    view.read_with(&cx, |v, _| {
        // Two cards on a line, a line for each group.
        let lines = v.state.grid_lines(2);
        assert_eq!(lines[1], GridLine::Cards(0..1));
        assert_eq!(lines[3], GridLine::Cards(1..3));
        let filters = v.model().filters();
        assert_eq!(
            filters,
            [
                "All · 4",
                "Photos · 3",
                "Records · 0",
                "Other documents · 1",
                "To fetch · 1",
                "Not attached · 1",
                ""
            ]
        );
    });
    click("list-order", &mut cx);
    click("list-order-1", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.state.order), Some(BY_YEAR));
    assert_eq!(
        headings(&view, &cx),
        [group("1870 to 1879", 2), group("Undated", 2)]
    );

    // The tags: one of them at least.
    click("list-tags", &mut cx);
    click("list-tag-0", &mut cx);
    assert_eq!(names(&view, &cx), ["Louis MOREAU"]);
    click("list-tag-1", &mut cx);
    assert!(view.read_with(&cx, |v, _| v.state.tags.contains(UNTAGGED)));
    assert_eq!(names(&view, &cx).len(), 4);
    click("list-tag-0", &mut cx);
    assert_eq!(names(&view, &cx).len(), 3);
    click("list-tags-close", &mut cx);
    assert!(cx.debug_bounds("list-tags-close").is_none());

    // The list keeps what is chosen, and has no group.
    view.update(&mut cx, |v, cx| v.set_tab(1, cx));
    cx.run_until_parked();
    assert_eq!(names(&view, &cx).len(), 3);
    assert_eq!(view.read_with(&cx, |v, _| v.state.order), None);
    // The words of the names are searched too.
    view.update(&mut cx, |v, cx| {
        v.state.set_tags(Default::default());
        v.state.set_text("moreau 1875");
        cx.notify();
    });
    assert_eq!(names(&view, &cx), ["Louis MOREAU"]);
    view.update(&mut cx, |v, cx| {
        v.state.set_text("nobody of that name");
        cx.notify();
    });
    cx.run_until_parked();
    click("list-show-all", &mut cx);
    assert_eq!(names(&view, &cx).len(), 4);
}

#[gpui::test]
async fn a_media_is_tagged_from_its_panel(cx: &mut TestAppContext) {
    let dir = TempDir::new("media-screen-tags");
    let (workspace, view, mut cx) = screen(cx, &dir).await;
    let two = handle("two.png", &workspace, &cx);
    view.update(&mut cx, |v, cx| v.select(&two, cx));
    cx.run_until_parked();
    // Its file is here: it is shown, and has no page.
    for there in ["detail-image", "media-view", "media-show"] {
        assert!(cx.debug_bounds(there).is_some(), "{there}");
    }
    assert!(cx.debug_bounds("media-page").is_none());
    let tags = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            db.get_media_from_handle(&two).unwrap().tag_list.len()
        })
    };
    click("detail-tags-edit", &mut cx);
    click("detail-tag-0", &mut cx);
    assert_eq!(tags(&cx), 1);
    // The panel stays open on the tags, and a second click takes it off.
    click("detail-tag-0", &mut cx);
    assert_eq!(tags(&cx), 0);
    click("detail-tag-0", &mut cx);
    click("detail-tags-done", &mut cx);
    // A click on a tag shows the media that have it.
    click("detail-tag-0", &mut cx);
    assert_eq!(names(&view, &cx), ["Louis MOREAU", "Louis MOREAU"]);
}

#[gpui::test]
async fn several_media_are_ticked(cx: &mut TestAppContext) {
    let dir = TempDir::new("media-screen-ticked");
    let (workspace, view, mut cx) = screen(cx, &dir).await;
    let count = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_media())
    };
    // Those of Louis, after the one of Anne.
    let place = |cx: &mut VisualTestContext| cx.debug_bounds("list-card-check-2");
    let before = place(&mut cx);
    click("list-card-check-1", &mut cx);
    // The cards stay where they are, for the next box.
    assert_eq!(place(&mut cx), before);
    click("list-card-check-2", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.checked_handles().len()), 2);
    // One of the two has the tag: a click gives it to both.
    click("detail-tag-0", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.model().tags()[0].count), 2);
    assert_eq!(view.read_with(&cx, |v, _| v.checked_handles().len()), 2);
    click("media-delete-ticked", &mut cx);
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert_eq!(count(&cx), 2);
    assert!(view.read_with(&cx, |v, _| v.state.checked.is_empty()));
    workspace.update_in(&mut cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
    assert_eq!(count(&cx), 4);
    // A click on a card leaves the ticks for that one.
    click("list-card-check-1", &mut cx);
    click("list-card-0", &mut cx);
    view.read_with(&cx, |v, _| {
        assert!(v.state.checked.is_empty());
        assert_eq!(v.detail().unwrap().title, "Anne ALBRAN");
    });
}

/// An image the site refuses says so on its card and in its panel, with its page to open and another try.
#[gpui::test]
async fn an_image_on_the_web_says_why_it_is_not_here(cx: &mut TestAppContext) {
    let dir = TempDir::new("media-screen-web");
    let (workspace, view, mut cx) = screen(cx, &dir).await;
    let web = handle(WEB, &workspace, &cx);
    click("list-web-show", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.state.filter), TO_FETCH);
    view.update(&mut cx, |v, cx| v.select(&web, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("media-page").is_some());
    assert!(cx.debug_bounds("media-view").is_none());
    click("media-fetch", &mut cx);
    let missing = view.read_with(&cx, |v, _| {
        let row = &v.state.rows[v.state.visible[0]];
        let panel = v.detail().unwrap().media.clone().unwrap();
        assert_eq!(panel.web, Some(true));
        assert!(panel.missing.unwrap().1.starts_with("The site did not"));
        row.card.as_ref().unwrap().missing.clone()
    });
    assert_eq!(missing.as_deref(), Some("Refused by the site"));
    // Once it has nothing to show, a filter is left.
    view.update(&mut cx, |v, cx| {
        v.state.set_filter(NOT_ATTACHED);
        cx.emit(ListEvent::DeleteMedia(vec![handle_of_letter(v)]));
    });
    cx.run_until_parked();
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert_eq!(view.read_with(&cx, |v, _| v.state.filter), 0);
}

fn handle_of_letter(view: &ListView) -> String {
    let mut rows = view.state.rows.iter();
    let letter = rows.find(|r| r.cells[3] == "letter.pdf").unwrap();
    letter.handle.clone()
}

/// The viewer goes through the images the screen shows, in its order, and leaves out what has none.
#[gpui::test]
async fn the_viewer_goes_to_the_next_image(cx: &mut TestAppContext) {
    let dir = TempDir::new("media-screen-viewer");
    let (workspace, view, mut cx) = screen(cx, &dir).await;
    let (one, two) = (
        handle("one.png", &workspace, &cx),
        handle("two.png", &workspace, &cx),
    );
    view.update(&mut cx, |v, cx| v.select(&two, cx));
    cx.run_until_parked();
    click("media-view", &mut cx);
    workspace.read_with(&cx, |ws, cx| {
        let document = ws.document().unwrap().read(cx);
        let strip = document.strip.iter().map(|line| line.handle.clone());
        assert_eq!(strip.collect::<Vec<_>>(), [one.clone(), two.clone()]);
        assert_eq!(document.index, 1);
    });
}
