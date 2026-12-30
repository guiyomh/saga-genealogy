//! "Duplicate media", a screen of Saga's own (`port/notes.md`, M9), on Gramps' example: identical images put together after a copy of the tree, those that look alike left to the user.

mod common;

use std::path::Path;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext};
use image::{Rgb, RgbImage, imageops};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::tools::model::ToolId;
use saga_app::tools::model::duplicate_media::GroupKind;
use saga_app::tools::steps::ToolRequest;
use saga_app::tools::view::ToolsView;
use saga_db::DbError;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_usecases::duplicate_media::different;
use saga_usecases::transcription::records_on;

/// A picture with something on it: `seed` changes what.
fn picture(seed: u32) -> RgbImage {
    RgbImage::from_fn(600, 400, |x, y| {
        let (column, line) = (x / 40, y / 40);
        let shade = (column * 7 + line * 13 + seed * column * line * 5) % 11 * 22;
        Rgb([shade as u8; 3])
    })
}

/// Three media of one content, one of them in another size, and another picture. The first two have a record each.
fn prepare(db: &mut DbGeneric, dir: &TempDir) -> [String; 4] {
    let view = picture(0);
    view.save(dir.file("view.png")).unwrap();
    std::fs::copy(dir.file("view.png"), dir.file("view (1).png")).unwrap();
    imageops::resize(&view, 1200, 800, imageops::FilterType::CatmullRom)
        .save(dir.file("large.png"))
        .unwrap();
    picture(3).save(dir.file("other.png")).unwrap();
    let source = db.get_source_handles().first().cloned();
    db.with_txn::<_, DbError>("media", |db, trans| {
        // The media of the example are not the matter.
        for handle in db.get_media_handles() {
            db.remove_media(&handle, trans);
        }
        let mut made = Vec::new();
        for (i, name) in ["view.png", "view (1).png", "large.png", "other.png"]
            .into_iter()
            .enumerate()
        {
            let mut media = Media::new();
            media.saga_id = Some(format!("T{i}"));
            media.path = name.to_owned();
            media.mime = "image/png".to_owned();
            media.desc = "Vervins, page 3".to_owned();
            let handle = db.add_media(&mut media, trans, true)?;
            if i < 2 {
                let mut citation = Citation::new();
                citation.page = format!("page 3, record no. {}", 6 + i);
                citation.source_handle = source.clone();
                let mut shown = MediaRef::new();
                shown.r#ref = Some(handle.clone());
                citation.media_list.push(shown);
                db.add_citation(&mut citation, trans, true)?;
            }
            made.push(handle);
        }
        Ok(made.try_into().unwrap())
    })
    .unwrap()
}

async fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
) -> (Entity<Workspace>, [String; 4], VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let media = prepare(&mut db, dir);
    db.close().unwrap();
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
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.set_thumbnail_dir(dir.file("thumb"));
        ws.set_tree(
            session::open_tree(Path::new(&path), false).unwrap(),
            window,
            cx,
        );
        ws.set_section(saga_app::shell::section::Section::Tools, cx);
    });
    cx.run_until_parked();
    (workspace, media, cx)
}

fn search(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<ToolsView> {
    let tools = workspace.read_with(cx, |ws, _| ws.tools_view().clone());
    tools.update(cx, |v, cx| v.open(ToolId::DuplicateMedia, cx));
    workspace.update(cx, |ws, cx| ws.run_tool_step(ToolRequest::MediaSearch, cx));
    cx.run_until_parked();
    tools
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    let at = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is shown"))
        .center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
async fn identical_images_are_put_together(cx: &mut TestAppContext) {
    let dir = TempDir::new("duplicate-media");
    let (workspace, [one, two, large, other], mut cx) = open(cx, &dir).await;
    let tools = search(&workspace, &mut cx);
    tools.read_with(&cx, |v, _| {
        let model = v.duplicate_media.as_ref().expect("the groups");
        assert!(!model.looking);
        assert_eq!(model.lists(), [[one.clone(), two.clone()]]);
        assert_eq!(model.groups[0].items[0].records.len(), 1);
        // The copy in another size is to check, the larger one proposed to stay, and nothing is ticked.
        let alike = &model.groups[1];
        assert_eq!(alike.kind, GroupKind::Alike);
        assert_eq!(alike.list(), [large.clone(), one.clone()]);
        assert!(!alike.ticked);
        assert_eq!(model.groups.len(), 2);
        assert!(model.size_text(&large).starts_with("1200 × 800 · "));
    });
    // Another one stays, then a look at them large.
    click("media-item-0-1", &mut cx);
    click("media-compare-0", &mut cx);
    assert!(cx.debug_bounds("media-compared").is_some());
    click("media-close", &mut cx);
    assert!(cx.debug_bounds("media-compared").is_none());
    let lists = tools.read_with(&cx, |v, _| v.duplicate_media.as_ref().unwrap().lists());
    assert_eq!(lists, [[two.clone(), one.clone()]]);

    workspace.update(&mut cx, |ws, cx| {
        ws.run_tool_step(ToolRequest::MediaMerge(lists), cx)
    });
    cx.run_until_parked();
    tools.read_with(&cx, |v, _| {
        assert!(v.errors.is_empty(), "{:?}", v.errors);
        let done = v.media_done.as_ref().expect("the result");
        assert_eq!((done.count, done.groups.len()), (1, 1));
        assert_eq!(done.groups[0].media, two);
        // The copy is the tree as it was.
        let mut copy = DbGeneric::load(&done.copy, true).unwrap();
        assert!(copy.has_media_handle(&one));
        copy.close().unwrap();
    });
    assert!(cx.debug_bounds("media-done").is_some());
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert!(!db.has_media_handle(&one) && db.has_media_handle(&other));
        // The two records stay two.
        assert_eq!(records_on(db, &two).len(), 2);
    });
    assert!(dir.file("view.png").is_file());

    click("media-undo", &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert!(db.has_media_handle(&one));
        assert_eq!(records_on(db, &two).len(), 1);
    });
}

#[gpui::test]
async fn images_said_different_do_not_come_back(cx: &mut TestAppContext) {
    let dir = TempDir::new("different-media");
    let (workspace, _, mut cx) = open(cx, &dir).await;
    let tools = search(&workspace, &mut cx);
    let alike = |cx: &VisualTestContext| {
        tools.read_with(cx, |v, _| {
            v.duplicate_media.as_ref().unwrap().count(GroupKind::Alike)
        })
    };
    assert_eq!(alike(&cx), 1);
    click("media-tab-alike", &mut cx);
    click("media-different-1", &mut cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(100));
    cx.run_until_parked();
    assert_eq!(alike(&cx), 0);
    workspace.read_with(&cx, |ws, _| {
        assert_eq!(different(&ws.tree().unwrap().db).len(), 1)
    });
    search(&workspace, &mut cx);
    assert_eq!(alike(&cx), 0);
}
