//! The portrait of a person, from the page that edits them and from their sheet (`saga_app::person::portrait`), headless, on example.gramps with images of the tests.

mod common;

use std::path::PathBuf;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext};
use saga_app::person::person_editor::PersonEditor;
use saga_app::person::portrait::view::PortraitBox;
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_calc::portrait::candidates;
use saga_db::DbGeneric;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;

struct Page {
    workspace: Entity<Workspace>,
    cx: VisualTestContext,
    person: String,
    dir: TempDir,
}

impl Page {
    /// The window on the home person, who has no media.
    async fn open(cx: &mut TestAppContext, tag: &str) -> Self {
        cx.update(|cx| {
            gpui_component::init(cx);
            saga_app::i18n::init_language("en_US");
        });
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
        let mut tree = session::open_tree(&path, false).unwrap();
        let media = dir.file("media");
        std::fs::create_dir_all(&media).unwrap();
        tree.db.set_mediapath(Some(&media.to_string_lossy()));
        let person = tree.db.get_default_handle().unwrap();
        let mut home = tree.db.get_person_from_handle(&person).unwrap();
        home.set_media_list(Vec::new());
        saga_usecases::edit::save_person(&mut tree.db, &mut home).unwrap();
        workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
        cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(950.)));
        cx.run_until_parked();
        Page {
            workspace,
            cx,
            person,
            dir,
        }
    }

    /// An image of 200 × 100 of its own colour.
    fn image(&self, name: &str, grey: u8) -> PathBuf {
        let path = self.dir.file(name);
        image::RgbImage::from_pixel(200, 100, image::Rgb([grey; 3]))
            .save(&path)
            .unwrap();
        path
    }

    fn click(&mut self, id: &'static str) {
        let point = self
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("{id}"))
            .center();
        self.cx.simulate_click(point, Modifiers::none());
        self.cx.run_until_parked();
    }

    /// Click `id`, which asks for a file, and answer `file`.
    fn give(&mut self, id: &'static str, file: PathBuf) {
        self.click(id);
        self.cx
            .simulate_path_prompt_response(move |_| Some(vec![file]));
        self.cx.run_until_parked();
    }

    fn edit(&mut self) -> (Entity<PersonEditor>, Entity<PortraitBox>) {
        let person = self.person.clone();
        self.workspace.update_in(&mut self.cx, |ws, window, cx| {
            ws.edit_person(Some(person), window, cx)
        });
        self.cx.run_until_parked();
        self.editor()
    }

    fn editor(&self) -> (Entity<PersonEditor>, Entity<PortraitBox>) {
        self.workspace
            .read_with(&self.cx, |ws, cx| match ws.editor() {
                Some(OpenEditor::Person(e)) => (e.clone(), e.read(cx).portrait.clone()),
                _ => panic!("no person page"),
            })
    }

    fn shown(&self, id: &'static str) -> bool {
        let mut cx = self.cx.clone();
        cx.debug_bounds(id).is_some()
    }

    fn read<R>(&self, f: impl FnOnce(&DbGeneric) -> R) -> R {
        self.workspace
            .read_with(&self.cx, |ws, _| f(&ws.tree().unwrap().db))
    }

    /// The media of the person, in order.
    fn media(&self) -> Vec<MediaRef> {
        self.read(|db| db.get_person_from_handle(&self.person).unwrap().media_list)
    }

    /// The portrait of the person in the tree.
    fn portrait(&self) -> Option<MediaRef> {
        self.read(|db| {
            let person = db.get_person_from_handle(&self.person).unwrap();
            candidates(db, &person).next().cloned()
        })
    }
}

/// A photo is chosen, framed and saved with the page; then taken off, put back, and taken off for good, the photo staying with the person.
#[gpui::test]
async fn the_portrait_is_chosen_framed_and_taken_off(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, "portrait-page").await;
    let photo = page.image("group.png", 90);
    page.edit();
    page.give("portrait-add", photo);
    assert!(page.shown("portrait-photo"));
    // Nothing in the tree yet.
    assert!(page.media().is_empty());

    page.click("portrait-frame");
    let (_, portrait) = page.editor();
    let crop = portrait.read_with(&page.cx, |p, _| p.crop.clone().unwrap());
    let before = crop.read_with(&page.cx, |c, _| c.frame);
    let from = page
        .cx
        .debug_bounds("portrait-crop-frame")
        .unwrap()
        .center();
    let to = from + gpui::point(gpui::px(-300.), gpui::px(0.));
    page.cx
        .simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    page.cx
        .simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    page.cx
        .simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    let after = crop.read_with(&page.cx, |c, _| c.frame);
    assert!(before.x > 0. && after.x == 0., "{} {}", before.x, after.x);
    page.click("portrait-crop-keep");
    assert!(!page.shown("portrait-crop"));
    page.click("editor-save");
    let saved = page.portrait().unwrap();
    assert_eq!(saved.rect, Some([0, 10, 30, 70]));

    page.edit();
    page.click("portrait-take-off");
    page.click("portrait-put-back");
    let (_, portrait) = page.editor();
    assert!(portrait.read_with(&page.cx, |p, _| p.change().is_none()));
    page.click("portrait-take-off");
    page.click("editor-save");
    assert!(page.portrait().is_none());
    assert_eq!(page.media().len(), 1);

    // The photo is among those to choose. Escape closes their panel, not the page.
    page.edit();
    page.click("portrait-from-tree");
    page.cx.simulate_keystrokes("escape");
    page.cx.run_until_parked();
    assert!(!page.shown("portrait-panel"));
    page.editor();
    page.click("portrait-from-tree");
    page.click("portrait-own-0");
    page.click("editor-save");
    assert_eq!(page.portrait().unwrap().rect, saved.rect);
    assert_eq!(page.media().len(), 1);
}

/// "Cancel" in the frame and leaving the page change nothing; a file that is not an image is refused with the reason in the box.
#[gpui::test]
async fn a_portrait_not_saved_leaves_nothing(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, "portrait-cancel").await;
    let photo = page.image("group.png", 90);
    let text = page.dir.file("notes.txt");
    std::fs::write(&text, "not an image").unwrap();
    page.edit();
    page.give("portrait-add", text);
    let (_, portrait) = page.editor();
    assert!(portrait.read_with(&page.cx, |p, _| p.refused().is_some()));
    page.give("portrait-add", photo);
    page.click("portrait-frame");
    page.click("portrait-crop-cancel");
    assert!(!page.shown("portrait-crop"));
    page.click("editor-cancel");
    assert!(page.cx.has_pending_prompt());
    page.cx.simulate_prompt_answer("Close without saving");
    page.cx.run_until_parked();
    assert!(page.media().is_empty());
}

/// In a narrow window the box is above the fields, and still answers.
#[gpui::test]
async fn the_portrait_in_a_narrow_window(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, "portrait-narrow").await;
    page.cx
        .simulate_resize(gpui::size(gpui::px(1000.), gpui::px(800.)));
    let photo = page.image("group.png", 90);
    page.edit();
    page.give("portrait-add", photo);
    assert!(page.shown("portrait-photo"));
}

/// On the sheet: the empty square takes a photo; the photo opens large, and "Change the portrait" leads to the photos to choose from. One Undo takes the photo back.
#[gpui::test]
async fn the_portrait_from_the_sheet(cx: &mut TestAppContext) {
    let mut page = Page::open(cx, "portrait-sheet").await;
    let photo = page.image("group.png", 90);
    page.give("sheet-portrait", photo);
    let first = page.portrait().unwrap().r#ref;

    page.click("sheet-portrait");
    page.workspace
        .read_with(&page.cx, |ws, _| assert!(ws.document().is_some()));
    page.click("document-change-portrait");
    page.workspace
        .read_with(&page.cx, |ws, _| assert!(ws.document().is_none()));
    assert!(page.shown("portrait-panel"));
    let other = page.image("alone.png", 160);
    page.give("portrait-file", other);
    page.click("editor-save");
    assert_ne!(page.portrait().unwrap().r#ref, first);
    assert_eq!(page.media().len(), 2);

    for _ in 0..2 {
        page.workspace
            .update_in(&mut page.cx, |ws, window, cx| ws.undo(window, cx));
        page.cx.run_until_parked();
    }
    assert!(page.media().is_empty());
}
