//! The editors D17 to D22 (batch 11 of `port/plans/etape-7-ecrans.md`): the styles of an edited note, then each editor opened from `Workspace::open_object`, edited, saved and undone. Their save rules are tested in `crates/saga-usecases/tests/editors_test.rs`.

mod common;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::family::family_editor::FamilyEditor;
use saga_app::media::media_editor::MediaEditor;
use saga_app::media::media_file::{framed, region_text};
use saga_app::person::person_editor::PersonEditor;
use saga_app::records::editor::frame::EditorEvent;
use saga_app::records::editor::sections::SectionRequest;
use saga_app::records::event_block::EventPage;
use saga_app::records::form_page::FormPage;
use saga_app::records::note_editor::{NoteEditor, edit_styled, note_types};
use saga_app::records::record_editor::{Record, RecordEditor};
use saga_app::session;
use saga_app::shell::Workspace;
use saga_app::shell::open_editor::OpenEditor;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::address::Address;
use saga_model::childreftype::ChildRefType;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_usecases::edit;

fn setup() {
    saga_app::i18n::init_language("en_US");
}

/// Save, check the transaction is one and named `message`, undo it.
fn once(db: &mut DbGeneric, message: &str, save: impl FnOnce(&mut DbGeneric) -> edit::Saved) {
    let before = db.get_undodb().undo_count();
    assert_eq!(save(db).expect("saved").as_deref(), Some(message));
    assert_eq!(db.get_undodb().undo_count(), before + 1);
    assert_eq!(
        edit::undo_label(db).as_deref(),
        Some(format!("Undo {message}").as_str())
    );
}

/// D21: a person framing a region of a media object is listed with the region in percent; Undo takes them off.
#[test]
fn people_framed_on_a_media() {
    setup();
    let mut db = example_db();
    let handle = db
        .iter_media()
        .filter_map(Result::ok)
        .filter_map(|m| m.handle)
        .find(|h| db.find_backlink_handles(h, Some(&["Person"])).is_empty())
        .expect("a media object of nobody");
    let mut person = db.iter_people().next().unwrap().unwrap();
    let mut media_ref = MediaRef::new();
    media_ref.r#ref = Some(handle.clone());
    media_ref.set_rectangle(Some([7, 10, 60, 21]));
    person.media_list.push(media_ref);
    edit::save_person(&mut db, &mut person).unwrap();
    let found = framed(&db, &handle);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].handle, person.handle.clone().unwrap());
    assert_eq!(region_text(found[0].rect), "7 %, 10 % → 60 %, 21 %");
    assert!(db.undo().unwrap());
    assert!(framed(&db, &handle).is_empty());
}

fn bold(ranges: Vec<(i64, i64)>) -> StyledTextTag {
    StyledTextTag::new(
        StyledTextTagType::from_value(StyledTextTagType::BOLD),
        None,
        ranges,
    )
}

fn link(ranges: Vec<(i64, i64)>) -> StyledTextTag {
    StyledTextTag::new(
        StyledTextTagType::from_value(StyledTextTagType::LINK),
        Some(StyleValue::Str("gramps://Source/handle/X".into())),
        ranges,
    )
}

fn ranges(text: &StyledText, kind: i32) -> Vec<(i64, i64)> {
    text.tags
        .iter()
        .filter(|t| t.name.value() == kind)
        .flat_map(|t| t.ranges.clone())
        .collect()
}

/// D22: the styles move with the text as `StyledTextBuffer` keeps its tags.
#[test]
fn note_styles_follow_the_text() {
    // "mariner" bold, "Port" a link.
    let old = StyledText {
        string: "He was mariner at Port.".into(),
        tags: vec![bold(vec![(7, 14)]), link(vec![(18, 22)])],
    };
    // Typed before the bold word: it moves.
    let t = edit_styled(&old, "He was a mariner at Port.");
    assert_eq!(ranges(&t, StyledTextTagType::BOLD), vec![(9, 16)]);
    assert_eq!(ranges(&t, StyledTextTagType::LINK), vec![(20, 24)]);
    // Typed at its end: the text takes the style of the character before.
    let t = edit_styled(&old, "He was mariners at Port.");
    assert_eq!(ranges(&t, StyledTextTagType::BOLD), vec![(7, 15)]);
    // Typed inside: it grows.
    let t = edit_styled(&old, "He was mari-ner at Port.");
    assert_eq!(ranges(&t, StyledTextTagType::BOLD), vec![(7, 15)]);
    // Typed at the end of a link: the link is not carried.
    let t = edit_styled(&old, "He was mariner at Portsall.");
    assert_eq!(ranges(&t, StyledTextTagType::LINK), vec![(18, 22)]);
    // A deletion across the start of the bold word cuts it: "s ma" goes.
    let t = edit_styled(&old, "He wariner at Port.");
    assert_eq!(ranges(&t, StyledTextTagType::BOLD), vec![(5, 10)]);
    // The whole word deleted: its tag goes.
    let t = edit_styled(&old, "He was  at Port.");
    assert!(ranges(&t, StyledTextTagType::BOLD).is_empty());
    // At the start of a line, the text takes the style of the character after.
    let lines = StyledText {
        string: "One\nTwo".into(),
        tags: vec![bold(vec![(4, 7)])],
    };
    let t = edit_styled(&lines, "One\nNo Two");
    assert_eq!(ranges(&t, StyledTextTagType::BOLD), vec![(4, 10)]);
    // No change, no change.
    assert_eq!(edit_styled(&old, &old.string), old);

    // Saved with its styles in one transaction.
    setup();
    let mut db = example_db();
    let mut note = Note::new("");
    note.set_styledtext(edit_styled(&old, "He was a mariner at Port."));
    note.set_format(Note::FORMATTED);
    once(&mut db, "Add Note", |db| edit::save_note(db, &mut note));
    let saved = db
        .get_note_from_handle(note.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        ranges(saved.get_styledtext(), StyledTextTagType::BOLD),
        vec![(9, 16)]
    );
    assert_eq!(saved.get_format(), Note::FORMATTED);
    assert!(db.undo().unwrap());
    // The types offered: Gramps' list, with the note's own kind.
    let offered = note_types(NoteType::PERSON);
    assert!(offered.contains(&NoteType::PERSON) && offered.contains(&NoteType::RESEARCH));
    assert!(!offered.contains(&NoteType::FAMILY));
}

// ---- The editors in the window ------------------------------------------

fn init(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        saga_app::i18n::init_language("en_US");
    });
}

async fn open(
    cx: &mut TestAppContext,
    tag: &str,
) -> (Entity<Workspace>, VisualTestContext, TempDir) {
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
    workspace.update_in(&mut cx, |ws, window, cx| ws.set_tree(tree, window, cx));
    (workspace, cx, dir)
}

fn first(workspace: &Entity<Workspace>, cx: &VisualTestContext, key: ObjKey) -> String {
    workspace.read_with(cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        match key {
            ObjKey::Family => db
                .iter_families()
                .filter_map(Result::ok)
                .find(|f| !f.get_child_ref_list().is_empty())
                .and_then(|f| f.handle),
            ObjKey::Place => db.iter_places().next().and_then(|p| p.ok()?.handle),
            ObjKey::Source => db.iter_sources().next().and_then(|p| p.ok()?.handle),
            ObjKey::Repository => db.iter_repositories().next().and_then(|p| p.ok()?.handle),
            ObjKey::Media => db.iter_media().next().and_then(|p| p.ok()?.handle),
            _ => db.iter_notes().next().and_then(|p| p.ok()?.handle),
        }
        .unwrap()
    })
}

fn save(editor: &Entity<impl gpui::EventEmitter<EditorEvent>>, cx: &mut VisualTestContext) {
    editor.update(cx, |_, cx| cx.emit(EditorEvent::Save { another: false }));
    cx.run_until_parked();
}

/// Undo the last change through Undo, after checking its label.
fn undo(workspace: &Entity<Workspace>, cx: &mut VisualTestContext, label: &str) {
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.undo_labels().0),
        Some(format!("Undo {label}"))
    );
    workspace.update_in(cx, |ws, window, cx| ws.undo(window, cx));
    cx.run_until_parked();
}

fn record(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<RecordEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Record(e)) => e.clone(),
        _ => panic!("no record editor"),
    })
}

/// D17 from the families list: a child's relationship to the father changed, saved, undone.
#[gpui::test]
async fn family_editor_from_the_list(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-family").await;
    let handle = first(&workspace, &cx, ObjKey::Family);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Family, &handle, window, cx)
    });
    let editor: Entity<FamilyEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Family(e)) => e.clone(),
        _ => panic!("no family editor"),
    });
    let child = editor.read_with(&cx, |e, _| e.children[0].0.r#ref.clone().unwrap());
    assert!(editor.read_with(&cx, |e, _| e.member(&child).is_some()));
    editor.update(&mut cx, |e, cx| {
        let adopted = ChildRefType::from_value(ChildRefType::ADOPTED);
        e.set_relation(0, true, adopted, cx)
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let family = ws
            .tree()
            .unwrap()
            .db
            .get_family_from_handle(&handle)
            .unwrap();
        assert_eq!(
            family.get_child_ref_list()[0].get_father_relation().value(),
            ChildRefType::ADOPTED
        );
    });
    undo(&workspace, &mut cx, "Edit Family");
    workspace.read_with(&cx, |ws, _| {
        let family = ws
            .tree()
            .unwrap()
            .db
            .get_family_from_handle(&handle)
            .unwrap();
        assert_eq!(
            family.get_child_ref_list()[0].get_father_relation().value(),
            ChildRefType::BIRTH
        );
    });
}

/// D18 from the places list: the name edited, coordinates pasted, the title computed again; saved and undone.
#[gpui::test]
async fn place_editor_from_the_list(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-place").await;
    let handle = first(&workspace, &cx, ObjKey::Place);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Place, &handle, window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("name", "Synthville", window, cx);
        e.paste_coordinates("48.6412, -3.4518", window, cx);
    });
    cx.run_until_parked();
    let title = editor.read_with(&cx, |e, _| e.title_preview().to_owned());
    assert!(title.starts_with("Synthville"), "{title}");
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let place = ws
            .tree()
            .unwrap()
            .db
            .get_place_from_handle(&handle)
            .unwrap();
        assert_eq!(place.get_name().get_value(), "Synthville");
        assert_eq!(place.get_latitude(), "48.6412");
        assert_eq!(place.get_longitude(), "-3.4518");
    });
    undo(&workspace, &mut cx, &format!("Edit Place ({title})"));
    workspace.read_with(&cx, |ws, _| {
        let place = ws
            .tree()
            .unwrap()
            .db
            .get_place_from_handle(&handle)
            .unwrap();
        assert_ne!(place.get_name().get_value(), "Synthville");
    });
}

/// D19 and D20 from the sources list: a source given a repository; the repository renamed.
#[gpui::test]
async fn source_and_repository_editors_from_the_list(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-source").await;
    let source = first(&workspace, &cx, ObjKey::Source);
    let repository = first(&workspace, &cx, ObjKey::Repository);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Source, &source, window, cx)
    });
    let editor = record(&workspace, &cx);
    let before = editor.read_with(&cx, |e, cx| match e.result(cx) {
        Record::Source(s) => s.reporef_list.len(),
        _ => panic!(),
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("title", "Synthetic census, 1872", window, cx);
        e.set_link(Some((repository.clone(), "x".into())), window, cx);
        e.reporefs.set_cell(before, 0, "6 M 412", window, cx);
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let s = ws
            .tree()
            .unwrap()
            .db
            .get_source_from_handle(&source)
            .unwrap();
        assert_eq!(s.get_title(), "Synthetic census, 1872");
        assert_eq!(s.reporef_list.len(), before + 1);
        assert_eq!(s.reporef_list[before].get_call_number(), "6 M 412");
    });
    undo(&workspace, &mut cx, "Edit Source (Synthetic census, 1872)");

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Repository, &repository, window, cx)
    });
    let editor = record(&workspace, &cx);
    assert!(editor.read_with(&cx, |e, _| !e.back_references().is_empty()));
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("name", "Synthetic archives", window, cx);
        let row = e.addresses.len();
        e.addresses.push(Address::new(), None, window, cx);
        e.addresses.set_cell(row, 2, "Port Synth", window, cx);
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let r = ws
            .tree()
            .unwrap()
            .db
            .get_repository_from_handle(&repository)
            .unwrap();
        assert_eq!(r.get_name(), "Synthetic archives");
        assert_eq!(r.address_list.last().unwrap().city, "Port Synth");
    });
    undo(&workspace, &mut cx, "Edit Repository (Synthetic archives)");
}

/// D21 from the media list: the title and the file changed, saved, undone; a missing file is refused in the editor.
#[gpui::test]
async fn media_editor_from_the_list(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-media-ui").await;
    let handle = first(&workspace, &cx, ObjKey::Media);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Media, &handle, window, cx)
    });
    let editor: Entity<MediaEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Media(e)) => e.clone(),
        _ => panic!("no media editor"),
    });
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_path("nowhere/missing.png", window, cx)
    });
    save(&editor, &mut cx);
    assert_eq!(
        editor.read_with(&cx, |e, _| e.error().map(|(t, _)| t.clone())),
        Some("There is no media matching the current path value!".to_owned())
    );
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../upstream/example/gramps/AntoineClaudet.png")
        .canonicalize()
        .unwrap();
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_description("Synthetic portrait", window, cx);
        e.set_path(&file.to_string_lossy(), window, cx);
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        assert!(ws.editor().is_none());
        let media = ws
            .tree()
            .unwrap()
            .db
            .get_media_from_handle(&handle)
            .unwrap();
        assert_eq!(media.get_description(), "Synthetic portrait");
        assert_eq!(media.get_mime_type(), "image/png");
    });
    undo(
        &workspace,
        &mut cx,
        "Edit Media Object (Synthetic portrait)",
    );
}

/// D22 from the notes list: the text edited, a tag created and set, saved, undone.
#[gpui::test]
async fn note_editor_from_the_list(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-note").await;
    let handle = first(&workspace, &cx, ObjKey::Note);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Note, &handle, window, cx)
    });
    let editor: Entity<NoteEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Note(e)) => e.clone(),
        _ => panic!("no note editor"),
    });
    assert!(editor.read_with(&cx, |e, _| !e.back_references().is_empty()));
    editor.update(&mut cx, |_, cx| {
        cx.emit(SectionRequest::NewTag("To check".into()))
    });
    cx.run_until_parked();
    undo_label_is(&workspace, &cx, "Undo Add Tag (To check)");
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_text("A rewritten synthetic note.", window, cx);
        e.kind = NoteType::RESEARCH;
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let note = db.get_note_from_handle(&handle).unwrap();
        assert_eq!(note.get(), "A rewritten synthetic note.");
        assert_eq!(note.get_type().value(), NoteType::RESEARCH);
        let tag = db.get_tag_from_handle(&note.tag_list[0]).unwrap();
        assert_eq!(tag.get_name(), "To check");
    });
    undo(&workspace, &mut cx, "Edit Note");
    undo(&workspace, &mut cx, "Add Tag (To check)");
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        assert_ne!(
            db.get_note_from_handle(&handle).unwrap().get(),
            "A rewritten synthetic note."
        );
    });
}

fn undo_label_is(workspace: &Entity<Workspace>, cx: &VisualTestContext, label: &str) {
    assert_eq!(
        workspace.read_with(cx, |ws, _| ws.undo_labels().0),
        Some(label.to_owned())
    );
}

/// A note made from a source's notes section comes back into that section.
#[gpui::test]
async fn new_note_from_a_section(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-section").await;
    let handle = first(&workspace, &cx, ObjKey::Source);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Source, &handle, window, cx)
    });
    let source = record(&workspace, &cx);
    source.update(&mut cx, |_, cx| {
        cx.emit(SectionRequest::New(ObjKey::Note, NoteType::SOURCE))
    });
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 2);
    let note: Entity<NoteEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Note(e)) => e.clone(),
        _ => panic!("no note editor"),
    });
    assert_eq!(
        note.read_with(&cx, |e, cx| e.note(cx).get_type().value()),
        NoteType::SOURCE
    );
    note.update_in(&mut cx, |e, window, cx| {
        e.set_text("A synthetic note.", window, cx)
    });
    save(&note, &mut cx);
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 1);
    save(&source, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let s = db.get_source_from_handle(&handle).unwrap();
        let last = db
            .get_note_from_handle(s.note_list.last().unwrap())
            .unwrap();
        assert_eq!(last.get(), "A synthetic note.");
    });
}

/// A synthetic Wikidata for "Suggest with Wikidata": a country, a département in it, a commune in the département; the commune is found by name only through the full-text search, as a misspelt name is.
struct FakeWikidata;

impl saga_calc::tool::wikidata::PlaceLookup for FakeWikidata {
    fn by_code(
        &mut self,
        _property: &str,
        _code: &str,
    ) -> Result<Vec<String>, saga_calc::tool::wikidata::LookupError> {
        Ok(Vec::new())
    }
    fn by_name(
        &mut self,
        _name: &str,
        _language: &str,
    ) -> Result<Vec<String>, saga_calc::tool::wikidata::LookupError> {
        Ok(Vec::new())
    }
    fn search_text(
        &mut self,
        text: &str,
    ) -> Result<Vec<String>, saga_calc::tool::wikidata::LookupError> {
        Ok(if text.starts_with("Vilneuve") {
            vec!["Q10".to_owned()]
        } else {
            Vec::new()
        })
    }
    fn entities(
        &mut self,
        ids: &[String],
    ) -> Result<Vec<saga_calc::tool::wikidata::Entity>, saga_calc::tool::wikidata::LookupError>
    {
        use saga_calc::tool::wikidata::{Claim, Entity, Rank};
        let claim = |item: &str| Claim {
            item: item.to_owned(),
            rank: Rank::Normal,
            start: None,
            end: None,
        };
        let entity = |id: &str, label: &str, class: &str, located_in: Vec<Claim>| {
            let mut e = Entity {
                id: id.to_owned(),
                ..Entity::default()
            };
            e.labels.insert("fr".to_owned(), label.to_owned());
            e.instance_of = vec![claim(class)];
            e.located_in = located_in;
            e
        };
        let mut commune = entity("Q10", "Villeneuve", "Q484170", vec![claim("Q4")]);
        commune
            .codes
            .insert("P374".to_owned(), vec!["99001".to_owned()]);
        commune.coordinates = Some((49.5, 3.25));
        commune
            .labels
            .insert("nl".to_owned(), "Nieuwstad".to_owned());
        let all = [
            entity("Q1", "Pays Z", "Q6256", Vec::new()),
            entity("Q4", "Dept X", "Q6465", vec![claim("Q1")]),
            commune,
        ];
        Ok(all.into_iter().filter(|e| ids.contains(&e.id)).collect())
    }
}

/// "Suggest with Wikidata" in a new place: the lookup runs on its own thread, a suggestion fills the name, language, the custom type "Commune", code, coordinates, the name in Dutch, the Wikidata link and the enclosing place the tree holds by its Wikidata link; saved, the custom type is kept, and kept again when the place is edited and saved once more.
#[gpui::test]
async fn place_editor_suggests_with_wikidata(cx: &mut TestAppContext) {
    use saga_app::records::record_editor::Suggest;
    let (workspace, mut cx, _dir) = open(cx, "editors-suggest").await;
    let department = first(&workspace, &cx, ObjKey::Place);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.new_object(ObjKey::Place, window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.lookup_maker = std::sync::Arc::new(|_| Box::new(FakeWikidata));
        e.by_item.insert("Q4".to_owned(), department.clone());
        e.set_field("name", "Vilneuve - Dept X", window, cx);
        e.start_suggest(cx);
    });
    for _ in 0..500 {
        if editor.read_with(&cx, |e, _| matches!(e.suggest, Suggest::Found(_))) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(150));
        cx.run_until_parked();
    }
    let found = editor.read_with(&cx, |e, _| match &e.suggest {
        Suggest::Found(found) => found.clone(),
        other => panic!("{other:?}"),
    });
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].context(), "Dept X, Pays Z · 99001");
    editor.update_in(&mut cx, |e, window, cx| {
        e.apply_suggestion(&found[0], window, cx)
    });
    let place = editor.read_with(&cx, |e, cx| match e.result(cx) {
        Record::Place(p) => p,
        _ => panic!(),
    });
    assert_eq!(place.get_name().get_value(), "Villeneuve");
    assert_eq!(place.get_name().get_language(), "fr");
    assert_eq!(place.get_type().string(), "Commune");
    assert_eq!(place.code, "99001");
    assert_eq!(
        (place.get_latitude(), place.get_longitude()),
        ("49.5", "3.25")
    );
    assert_eq!(place.alt_names.len(), 1);
    assert_eq!(place.alt_names[0].get_value(), "Nieuwstad");
    assert_eq!(
        place.urls[0].get_path(),
        "https://www.wikidata.org/wiki/Q10"
    );
    assert_eq!(place.placeref_list.len(), 1);
    assert_eq!(place.placeref_list[0].r#ref.as_ref(), Some(&department));
    save(&editor, &mut cx);
    let handle = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let place = db
            .iter_places()
            .filter_map(Result::ok)
            .find(|p| p.code == "99001")
            .expect("saved");
        assert_eq!(place.get_type().string(), "Commune");
        place.handle.unwrap()
    });
    // Edited again: the custom type stays, though it is not one of the chips.
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Place, &handle, window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("code", "99002", window, cx)
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let place = ws
            .tree()
            .unwrap()
            .db
            .get_place_from_handle(&handle)
            .unwrap();
        assert_eq!(place.code, "99002");
        assert_eq!(place.get_type().string(), "Commune");
    });
}

/// The sources' hierarchy: "+ Citation" adds a citation to the selected source (`CitationTreeView.share`), "+ Source" a source with a reference to the selected repository; each saved, then undone.
#[gpui::test]
async fn new_citation_and_source_from_the_hierarchy(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-hierarchy").await;
    let source = first(&workspace, &cx, ObjKey::Source);
    let repository = first(&workspace, &cx, ObjKey::Repository);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.new_object_in(
            ObjKey::Citation,
            &(ObjKey::Source, source.clone()),
            window,
            cx,
        )
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("page", "vue 12", window, cx)
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let citation = db
            .iter_citations()
            .filter_map(Result::ok)
            .find(|c| c.get_page() == "vue 12")
            .unwrap();
        assert_eq!(citation.source_handle.as_deref(), Some(source.as_str()));
    });
    undo(&workspace, &mut cx, "Add Citation (vue 12)");

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.new_object_in(
            ObjKey::Source,
            &(ObjKey::Repository, repository.clone()),
            window,
            cx,
        )
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("title", "Synthetic register, 1843", window, cx)
    });
    save(&editor, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let source = db
            .iter_sources()
            .filter_map(Result::ok)
            .find(|s| s.get_title() == "Synthetic register, 1843")
            .unwrap();
        assert_eq!(source.reporef_list.len(), 1);
        assert_eq!(
            source.reporef_list[0].r#ref.as_deref(),
            Some(repository.as_str())
        );
    });
    undo(&workspace, &mut cx, "Add Source (Synthetic register, 1843)");
}

/// The number of a record has a field of its own beside the page (a Saga addition): both are saved in the page, where Gramps reads them, and an edited citation shows them apart again.
#[gpui::test]
async fn a_citation_has_a_record_number(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-record-number").await;
    let source = first(&workspace, &cx, ObjKey::Source);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.new_object_in(ObjKey::Citation, &(ObjKey::Source, source), window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("page", "view 122", window, cx);
        e.set_field("number", "3", window, cx);
        assert_eq!(e.record_page(cx), "view 122, record no. 3");
    });
    save(&editor, &mut cx);
    let handle = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_citations()
            .filter_map(Result::ok)
            .find(|c| c.get_page() == "view 122, record no. 3")
            .and_then(|c| c.handle)
            .unwrap()
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Citation, &handle, window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        assert_eq!(e.record_page(cx), "view 122, record no. 3");
        e.set_field("number", "", window, cx);
        assert_eq!(e.record_page(cx), "view 122");
    });
}

/// The images of a citation's record are shown beside the fields (a Saga addition). An image kept while the editor is open is shown too, is not a change of the editor, and saving the editor keeps it.
#[gpui::test]
async fn a_citation_shows_the_images_of_its_record(cx: &mut TestAppContext) {
    use saga_calc::tool::recordimage::RecordImage;
    setup();
    let dir = TempDir::new("editors-record-picture");
    let path = example_saga(&dir.file("example.saga"));
    let link = "https://archives.aisne.fr/ark:/63271/vtsynthetic01/daogrp/0/12";
    // A citation without an image, in a tree whose media are in the test's folder.
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let mut citation = saga_model::citation::Citation {
        page: "view 122".into(),
        source_handle: db.iter_sources().next().unwrap().unwrap().handle,
        ..Default::default()
    };
    edit::save_citation(&mut db, &mut citation).unwrap();
    let citation = citation.handle.unwrap();
    db.close().unwrap();
    let window = cx
        .update(|cx| {
            gpui_component::init(cx);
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
        ws.open_object(ObjKey::Citation, &citation, window, cx)
    });
    let keep = |cx: &mut VisualTestContext, name: &str| {
        let mut bytes = std::io::Cursor::new(Vec::new());
        // Two different images: the same one would be used again.
        let width = 40 + u32::try_from(name.len()).unwrap();
        image::DynamicImage::new_rgb8(width, 20)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        let image = RecordImage {
            bytes: bytes.into_inner(),
            file_name: name.into(),
        };
        workspace.update_in(cx, |ws, window, cx| {
            ws.keep_record_image(&citation, link, Ok(image), window, cx)
        });
        cx.run_until_parked();
    };
    let editor = record(&workspace, &cx);
    assert!(editor.read_with(&cx, |e, _| e.picture.is_none()));

    keep(&mut cx, "one.png");
    keep(&mut cx, "other.png");
    let picture = editor.read_with(&cx, |e, _| e.picture.clone().unwrap());
    picture.update(&mut cx, |p, cx| {
        assert_eq!((p.files().len(), p.index()), (2, 0));
        assert!(p.is_shown());
        let fitted = p.current_scale();
        p.zoom(true, cx);
        assert!(p.current_scale() > fitted);
        for _ in 0..12 {
            p.zoom(true, cx);
        }
        assert_eq!(p.current_scale(), 8.);
        p.fit(cx);
        assert_eq!(p.current_scale(), fitted);
        p.step(true, cx);
        p.step(true, cx);
        assert_eq!(p.index(), 0);
        p.step(false, cx);
        assert_eq!(p.index(), 1);
    });
    cx.run_until_parked();
    assert!(picture.read_with(&cx, |p, _| p.is_shown()));

    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("number", "3", window, cx)
    });
    save(&editor, &mut cx);
    let saved = workspace.read_with(&cx, |ws, _| {
        ws.tree()
            .unwrap()
            .db
            .get_citation_from_handle(&citation)
            .unwrap()
    });
    assert_eq!(saved.page, "view 122, record no. 3");
    assert_eq!(saved.media_list.len(), 2);

    // "+ Add an image": the next page of the record, from a file, is shown at once and kept by a save.
    let file = dir.file("next.png");
    image::DynamicImage::new_rgb8(40, 20).save(&file).unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Citation, &citation, window, cx)
    });
    cx.run_until_parked();
    let button = cx.debug_bounds("record-add-image").unwrap().center();
    cx.simulate_click(button, gpui::Modifiers::default());
    let chosen = file.clone();
    cx.simulate_path_prompt_response(move |options| {
        assert!(options.multiple);
        Some(vec![chosen])
    });
    cx.run_until_parked();
    let editor = record(&workspace, &cx);
    let picture = editor.read_with(&cx, |e, _| e.picture.clone().unwrap());
    assert_eq!(picture.read_with(&cx, |p, _| p.files().len()), 3);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("number", "4", window, cx)
    });
    save(&editor, &mut cx);
    let saved = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.get_citation_from_handle(&citation).unwrap()
    });
    assert_eq!(saved.page, "view 122, record no. 4");
    assert_eq!(saved.media_list.len(), 3);
}

fn click(id: &'static str, cx: &mut VisualTestContext) {
    let point = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id}"))
        .center();
    cx.simulate_click(point, gpui::Modifiers::none());
    cx.run_until_parked();
}

fn person_page(workspace: &Entity<Workspace>, cx: &VisualTestContext) -> Entity<PersonEditor> {
    workspace.read_with(cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Person(e)) => e.clone(),
        _ => panic!("no person page"),
    })
}

/// "Delete…" in the media editor asks first; then the media, the references to it and its editor are gone, and a page kept as a draft does not bring the reference back. One Undo restores them.
#[gpui::test]
async fn a_media_is_deleted_from_its_editor(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-media-delete").await;
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(950.)));
    let (person, media) = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        db.iter_people()
            .filter_map(Result::ok)
            .find_map(|p| Some((p.handle?, p.media_list.first()?.r#ref.clone()?)))
            .unwrap()
    });
    let refers = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let person = db.get_person_from_handle(&person).unwrap();
            person
                .media_list
                .iter()
                .any(|r| r.r#ref.as_ref() == Some(&media))
        })
    };
    let exists = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            ws.tree().unwrap().db.has_handle(ObjKey::Media, &media)
        })
    };
    assert!(refers(&cx));
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(person.clone()), window, cx)
    });
    let page = person_page(&workspace, &cx);
    page.update_in(&mut cx, |e, window, cx| {
        e.set_field("nick", "Synthetic", window, cx)
    });
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Media, &media, window, cx)
    });
    cx.run_until_parked();

    click("media-delete", &mut cx);
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(exists(&cx));
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_some()));

    click("media-delete", &mut cx);
    cx.simulate_prompt_answer("Delete");
    cx.run_until_parked();
    assert!(!exists(&cx));
    assert!(!refers(&cx));
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_none()));

    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.edit_person(Some(person.clone()), window, cx)
    });
    let page = person_page(&workspace, &cx);
    save(&page, &mut cx);
    assert!(!refers(&cx), "the draft brought the reference back");
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.undo(window, cx);
        ws.undo(window, cx);
    });
    cx.run_until_parked();
    assert!(exists(&cx));
    assert!(refers(&cx));
}

/// The image of a record, once saved, shows under its source on the person's page: "Take off" takes it off that event alone, and leaves the source and the image in the tree. So does the one of an event without a source.
#[gpui::test]
async fn a_saved_image_is_taken_off_an_event(cx: &mut TestAppContext) {
    use saga_app::person::person_editor::{BIRTH, DEATH};
    let (workspace, mut cx, dir) = open(cx, "editors-image-off").await;
    cx.simulate_resize(gpui::size(gpui::px(1500.), gpui::px(1400.)));
    let file = dir.file("record.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\n").unwrap();
    workspace.update_in(&mut cx, |ws, window, cx| ws.edit_person(None, window, cx));
    let page = person_page(&workspace, &cx);
    page.update_in(&mut cx, |e, window, cx| {
        e.set_field("given", "Jeanne", window, cx);
        e.set_field("surname", "Synthetic", window, cx);
        e.set_gender(saga_model::person::Person::FEMALE, cx);
        e.set_date(BIRTH, "1815", window, cx);
        e.set_block_field(BIRTH, "source", "A synthetic register", window, cx);
        e.add_images(BIRTH, vec![file.clone()], cx);
        e.set_date(DEATH, "1900", window, cx);
        e.add_images(DEATH, vec![file.clone()], cx);
    });
    save(&page, &mut cx);
    let person = workspace.read_with(&cx, |ws, _| ws.selected().unwrap().to_owned());
    // The media of the source of the birth, then those of the death itself.
    let media = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let person = db.get_person_from_handle(&person).unwrap();
            let event = |r: Option<&saga_model::eventref::EventRef>| {
                let handle = r.unwrap().r#ref.clone().unwrap();
                db.get_event_from_handle(&handle).unwrap()
            };
            let birth = event(person.get_birth_ref());
            assert_eq!(birth.citation_list.len(), 1);
            let citation = db
                .get_citation_from_handle(&birth.citation_list[0])
                .unwrap();
            let death = event(person.get_death_ref());
            (citation.media_list.len(), death.media_list.len())
        })
    };
    let total = |cx: &VisualTestContext| {
        workspace.read_with(cx, |ws, _| ws.tree().unwrap().db.get_number_of_media())
    };
    assert_eq!(media(&cx), (1, 1));
    let before = total(&cx);

    for (button, left) in [
        ("person-death-media-off-0", (1, 0)),
        ("person-birth-source-0-media-off-0", (0, 0)),
    ] {
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.edit_person(Some(person.clone()), window, cx)
        });
        cx.run_until_parked();
        let page = person_page(&workspace, &cx);
        click(button, &mut cx);
        assert!(cx.debug_bounds(button).is_none(), "{button} is still there");
        assert!(page.read_with(&cx, |e, cx| e.is_changed(cx)));
        save(&page, &mut cx);
        assert_eq!(media(&cx), left);
        assert_eq!(total(&cx), before);
    }
}

/// The address of a record typed in the editor of its citation becomes a link, which the person's sheet opens; another text is refused, and one Undo takes the link and its note back.
#[gpui::test]
async fn the_link_of_a_record_is_added_to_its_citation(cx: &mut TestAppContext) {
    const ADDRESS: &str = "https://archives.example.org/ark:/1/abc/12";
    let (workspace, mut cx, _dir) = open(cx, "editors-citation-link").await;
    let state = |cx: &VisualTestContext, handle: &str| {
        workspace.read_with(cx, |ws, _| {
            let db = &ws.tree().unwrap().db;
            let citation = db.get_citation_from_handle(handle).unwrap();
            let links = saga_usecases::citation_links::of(db, &citation);
            (links, citation.page, db.get_number_of_notes())
        })
    };
    let handle = workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let mut citations = db.iter_citations().filter_map(Result::ok);
        let bare = citations.find(|c| c.note_list.is_empty());
        bare.and_then(|c| c.handle)
            .expect("a citation without notes")
    });
    let (links, page, notes) = state(&cx, &handle);
    assert!(links.is_empty());
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Citation, &handle, window, cx)
    });
    let editor = record(&workspace, &cx);
    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("address", "vue 12", window, cx)
    });
    save(&editor, &mut cx);
    assert!(editor.read_with(&cx, |e, _| e.error().is_some()));
    assert_eq!(state(&cx, &handle), (Vec::new(), page.clone(), notes));

    editor.update_in(&mut cx, |e, window, cx| {
        e.set_field("address", &format!(" {ADDRESS} "), window, cx);
        e.set_text("Lu en salle.", window, cx);
    });
    save(&editor, &mut cx);
    assert!(workspace.read_with(&cx, |ws, _| ws.editor().is_none()));
    let linked = (vec![ADDRESS.to_owned()], page.clone(), notes + 2);
    assert_eq!(state(&cx, &handle), linked);
    undo(&workspace, &mut cx, &format!("Edit Citation ({page})"));
    assert_eq!(state(&cx, &handle), (Vec::new(), page, notes));
}
