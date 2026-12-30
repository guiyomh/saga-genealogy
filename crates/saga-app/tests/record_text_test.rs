//! The text of a record beside its image (`saga_app::media::record_text`), a screen of Saga's own, on Gramps' example with an invented record.

mod common;

use std::path::Path;

use common::{TempDir, example_saga};
use gpui::{AppContext, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};
use image::{Rgb, RgbImage};
use saga_app::media::document_view::{DocumentEvent, DocumentView};
use saga_app::media::record_text::RecordText;
use saga_app::media::record_text::model::{Side, Tab};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_usecases::edit;
use saga_usecases::media::add_citation_files;
use saga_usecases::transcription::{Holder, of_citation, text};

const ORIGINAL: &str = "Op heden den tweeden Mei\n\nzijn voor ons gecompareerd Pieter Verlinde [?]\n\nen Anna Claes, landbouwster [?]";
const TRANSLATION: &str = "Ce jour deux mai\n\nont comparu devant nous Pierre Verlinde [?]\n\net Anna Claes, cultivatrice [?]";

/// The viewer on an image with one record, whose text holds its translation in one note.
async fn open(
    cx: &mut TestAppContext,
    dir: &TempDir,
) -> (Entity<Workspace>, String, VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
    let file = dir.file("register.png");
    RgbImage::from_pixel(200, 100, Rgb([250, 245, 230]))
        .save(&file)
        .unwrap();
    let path = example_saga(&dir.file("example.saga"));
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let mut citation = Citation {
        page: "page 3, record no. 8".into(),
        source_handle: db.iter_sources().next().unwrap().unwrap().handle,
        ..Default::default()
    };
    edit::save_citation(&mut db, &mut citation).unwrap();
    let citation = citation.handle.unwrap();
    add_citation_files(&mut db, &citation, &[file]).unwrap();
    let mut note = Note::new(&format!(
        "{ORIGINAL}\n\n--- Traduction ---\n\n{TRANSLATION}"
    ));
    note.set_type(NoteType::Transcript);
    db.with_txn::<_, saga_db::DbError>("note", |db, trans| {
        db.add_note(&mut note, trans, true)?;
        let mut citation = db.get_citation_from_handle(&citation)?;
        citation.add_note(note.handle.clone().unwrap());
        citation.media_list[0].set_rectangle(Some([10, 20, 60, 90]));
        db.commit_citation(&mut citation, trans, None);
        Ok(())
    })
    .unwrap();
    let image = image_of(&db, &citation);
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
        let tree = session::open_tree(Path::new(&path), false).unwrap();
        ws.set_tree(tree, window, cx);
        ws.view_media(&image, window, cx);
    });
    cx.run_until_parked();
    (workspace, citation, cx)
}

fn image_of(db: &DbGeneric, citation: &str) -> String {
    let citation = db.get_citation_from_handle(citation).unwrap();
    citation.media_list[0].r#ref.clone().unwrap()
}

fn viewer(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<DocumentView> {
    workspace.read_with(cx, |ws, _| ws.document().cloned().unwrap())
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    let at = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is shown"))
        .center();
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn pane(view: &Entity<DocumentView>, cx: &VisualTestContext) -> Entity<RecordText> {
    view.read_with(cx, |v, _| v.text.clone().expect("the text"))
}

/// The card says the first lines; the pane shows the text, its translation or both, without a change to the tree.
#[gpui::test]
async fn a_text_is_read_beside_its_image(cx: &mut TestAppContext) {
    let dir = TempDir::new("record-text-read");
    let (workspace, citation, mut cx) = open(cx, &dir).await;
    let view = viewer(&workspace, &cx);
    click("document-record-text-0", &mut cx);
    let text = pane(&view, &cx);
    text.read_with(&cx, |t, _| {
        assert_eq!(t.tab(), Tab::Translation);
        assert_eq!(t.uncertain(), 2);
    });
    // The image is on the frame of the record, which fills its width.
    let scale = view.read_with(&cx, |v, _| v.current_scale());
    click("record-text-both", &mut cx);
    assert!(cx.debug_bounds("record-text-edit").is_some());
    text.read_with(&cx, |t, _| assert_eq!(t.uncertain(), 2));
    click("record-text-original", &mut cx);
    assert_eq!(view.read_with(&cx, |v, _| v.current_scale()), scale);

    // What is looked for, in the texts shown, without the accents and the case.
    text.update_in(&mut cx, |t, window, cx| t.look_for("anna", window, cx));
    cx.run_until_parked();
    text.read_with(&cx, |t, cx| assert_eq!(t.found(cx), 1));
    click("record-text-both", &mut cx);
    text.read_with(&cx, |t, cx| assert_eq!(t.found(cx), 2));

    click("record-text-word-after", &mut cx);
    click("record-text-original", &mut cx);
    click("record-text-copy", &mut cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text());
    assert_eq!(copied.as_deref(), Some(ORIGINAL));

    workspace.read_with(&cx, |ws, _| {
        let note = of_citation(&ws.tree().unwrap().db, &citation).unwrap();
        assert!(note.get().contains("--- Traduction ---"));
    });
    click("record-text-back", &mut cx);
    assert!(view.read_with(&cx, |v, _| v.text.is_none()));
    assert!(cx.debug_bounds("document-record-text-0").is_some());
}

/// The edge of the text is pulled: the image leaves it the room, and the next text opens as wide.
#[gpui::test]
async fn the_text_is_made_wider(cx: &mut TestAppContext) {
    let dir = TempDir::new("record-text-width");
    let (workspace, _, mut cx) = open(cx, &dir).await;
    cx.simulate_resize(gpui::size(px(1500.), px(1000.)));
    cx.run_until_parked();
    let view = viewer(&workspace, &cx);
    click("document-record-text-0", &mut cx);
    let edge = |cx: &mut VisualTestContext| cx.debug_bounds("document-text-edge").unwrap().center();
    let from = edge(&mut cx);
    cx.simulate_mouse_down(from, gpui::MouseButton::Left, Modifiers::default());
    let to = from - point(px(120.), px(0.));
    cx.simulate_mouse_move(to, gpui::MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, gpui::MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
    assert_eq!(edge(&mut cx).x, to.x);
    click("record-text-back", &mut cx);
    click("document-record-text-0", &mut cx);
    assert_eq!(edge(&mut cx).x, to.x);
    // Side by side needs more, and gives it back.
    click("record-text-both", &mut cx);
    assert!(edge(&mut cx).x < to.x);
    click("record-text-translation", &mut cx);
    assert_eq!(edge(&mut cx).x, to.x);
    assert!(view.read_with(&cx, |v, _| v.text.is_some()));
}

/// The two texts are corrected where they are read, and only then have each their note; leaving asks about what is typed.
#[gpui::test]
async fn a_text_is_corrected_in_place(cx: &mut TestAppContext) {
    let dir = TempDir::new("record-text-correct");
    let (workspace, citation, mut cx) = open(cx, &dir).await;
    let view = viewer(&workspace, &cx);
    click("document-record-text-0", &mut cx);
    let text_pane = pane(&view, &cx);
    let sure = TRANSLATION.replacen(" [?]", "", 1);
    let type_it = |typed: &str, cx: &mut VisualTestContext| {
        text_pane.update_in(cx, |t, window, cx| {
            t.type_text(Side::Translation, typed, window, cx)
        });
        cx.run_until_parked();
    };
    click("record-text-edit", &mut cx);
    type_it(&sure, &mut cx);

    // The pane, then the viewer, ask before they close.
    click("record-text-back", &mut cx);
    assert!(text_pane.read_with(&cx, |t, _| t.is_asking()));
    click("record-text-go-on", &mut cx);
    view.update(&mut cx, |v, cx| v.leave(DocumentEvent::Close, cx));
    cx.run_until_parked();
    assert!(text_pane.read_with(&cx, |t, _| t.is_asking()));
    click("record-text-go-on", &mut cx);

    click("record-text-save", &mut cx);
    let read = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let holder = Holder::Citation(citation.clone());
            let text = text(&ws.tree().unwrap().db, &holder).unwrap();
            (text.original, text.translation)
        })
    };
    assert_eq!(read(&cx), (ORIGINAL.to_owned(), Some(sure.clone())));
    text_pane.read_with(&cx, |t, _| {
        assert!(!t.is_editing());
        assert_eq!(t.tab(), Tab::Translation);
        assert_eq!(t.uncertain(), 1);
    });
    workspace.read_with(&cx, |ws, _| {
        let note = of_citation(&ws.tree().unwrap().db, &citation).unwrap();
        assert_eq!(note.get(), ORIGINAL);
    });

    // Given up: the viewer closes as it was asked, and the tree keeps what it had.
    click("record-text-edit", &mut cx);
    type_it("Autre chose", &mut cx);
    view.update(&mut cx, |v, cx| v.leave(DocumentEvent::Close, cx));
    cx.run_until_parked();
    click("record-text-discard", &mut cx);
    assert!(workspace.read_with(&cx, |ws, _| ws.document().is_none()));
    assert_eq!(read(&cx).1, Some(sure));
}

/// A text changed elsewhere, as by the assistant, does not take the place of what is being typed; a record without a translation gets one from the pane.
#[gpui::test]
async fn a_translation_is_added(cx: &mut TestAppContext) {
    let dir = TempDir::new("record-text-add");
    let (workspace, citation, mut cx) = open(cx, &dir).await;
    let holder = Holder::Citation(citation.clone());
    let view = viewer(&workspace, &cx);
    let elsewhere = |original: &str, cx: &mut VisualTestContext| {
        let note = view.read_with(cx, |v, _| {
            let mut records = v.document.records();
            let text = records.next().unwrap().2.transcription.clone();
            text.unwrap().note
        });
        view.update(cx, |_, cx| {
            cx.emit(DocumentEvent::CorrectText {
                citation: Some(citation.clone()),
                note,
                original: original.to_owned(),
                translation: None,
            })
        });
        cx.run_until_parked();
    };
    elsewhere("Op heden", &mut cx);
    click("document-record-text-0", &mut cx);
    let text_pane = pane(&view, &cx);
    assert!(cx.debug_bounds("record-text-both").is_none());
    click("record-text-add", &mut cx);
    text_pane.update_in(&mut cx, |t, window, cx| {
        t.type_text(Side::Translation, "Ce jour", window, cx)
    });
    elsewhere("Op heden den", &mut cx);
    assert!(text_pane.read_with(&cx, |t, cx| t.is_editing() && t.is_changed(cx)));
    click("record-text-save", &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let text = text(&ws.tree().unwrap().db, &holder).unwrap();
        assert_eq!(text.translation.as_deref(), Some("Ce jour"));
        // The text the user did not touch is the new one.
        assert_eq!(text.original, "Op heden den");
    });
}
