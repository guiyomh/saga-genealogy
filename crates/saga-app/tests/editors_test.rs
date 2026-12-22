//! The editors D17 to D22 (batch 11 of `port/plans/etape-7-ecrans.md`): the save rules of `saga_app::edit` on Gramps' example, each in one transaction that `DbGeneric::undo` takes back, the styles of an edited note, then each editor opened from `Workspace::open_object`, edited, saved and undone.

mod common;

use common::{TempDir, example_db, example_saga};
use gpui::{AppContext, Entity, TestAppContext, VisualTestContext};
use saga_app::document::MediaPaths;
use saga_app::edit::{self, SaveError};
use saga_app::editor::{EditorEvent, SectionRequest};
use saga_app::family_editor::{FamilyEditor, next_relation};
use saga_app::media_editor::{MediaEditor, framed, region_text};
use saga_app::note_editor::{NoteEditor, edit_styled, note_types};
use saga_app::record_editor::{Record, RecordEditor};
use saga_app::session;
use saga_app::shell::{OpenEditor, Workspace};
use saga_db::dbconst::ObjKey;
use saga_db::file::FileEnv;
use saga_db::generic::DbGeneric;
use saga_model::address::Address;
use saga_model::childreftype::ChildRefType;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::srcmediatype::SourceMediaType;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::url::Url;
use saga_model::urltype::UrlType;

fn setup() {
    saga_app::i18n::init_language("en_US");
}

fn date(text: &str) -> saga_date::date::Date {
    saga_app::editor::parse_date(text)
}

fn dialog_title(result: Result<Option<String>, SaveError>) -> String {
    match result {
        Err(SaveError::Dialog { title, .. }) => title,
        other => panic!("expected a dialog, got {other:?}"),
    }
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

/// D18: a new place with another name in another language, enclosed by a place of the tree from a date, and coordinates pasted; Undo takes it back.
#[test]
fn place_with_names_enclosure_and_coordinates() {
    setup();
    let mut db = example_db();
    let enclosing = db.iter_places().next().unwrap().unwrap();
    let mut place = Place::new();
    let mut name = PlaceName::new();
    name.set_value("Synthville".into());
    name.set_language("fr".into());
    place.set_name(name);
    let mut other = PlaceName::new();
    other.set_value("Synthstadt".into());
    other.set_language("de".into());
    other.set_date_object(date("before 1850"));
    place.alt_names.push(other);
    let mut up = PlaceRef::new();
    up.r#ref = enclosing.handle.clone();
    up.set_date_object(date("from 1790"));
    place.placeref_list.push(up);
    // `set_latlongitude` of a pasted "latitude, longitude".
    let (lat, lon) = edit::split_latlon("48,6412, -3,4518").unwrap();
    assert_eq!((lat.as_str(), lon.as_str()), ("48.6412", "-3.4518"));
    assert_eq!(
        edit::split_latlon("1.5,2.5"),
        Some(("1.5".into(), "2.5".into()))
    );
    assert_eq!(edit::split_latlon("48.6412"), None);
    assert_eq!(edit::latitude_error(&lat), None);
    assert_eq!(edit::longitude_error(&lon), None);
    assert_eq!(edit::latitude_error(""), None);
    assert!(
        edit::latitude_error("north")
            .unwrap()
            .starts_with("Invalid latitude")
    );
    assert!(
        edit::longitude_error("200x")
            .unwrap()
            .starts_with("Invalid longitude")
    );
    place.set_latitude(lat);
    place.set_longitude(lon);
    let title = saga_calc::display_place::displayer()
        .display(&db, Some(&place), None, 0)
        .unwrap();
    let parent = saga_calc::display_place::displayer()
        .display(&db, Some(&enclosing), None, 0)
        .unwrap();
    assert_eq!(title, format!("Synthville, {parent}"));
    let places = db.get_number_of(ObjKey::Place);
    once(&mut db, &format!("Add Place ({title})"), |db| {
        edit::save_place(db, &mut place)
    });
    let saved = db
        .get_place_from_handle(place.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.alt_names[0].get_value(), "Synthstadt");
    assert_eq!(saved.placeref_list[0].r#ref, enclosing.handle);
    assert_eq!(saved.get_latitude(), "48.6412");
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of(ObjKey::Place), places);
}

/// D19: a source given two repositories, with call number and media type, saved in one transaction.
#[test]
fn source_with_repositories() {
    setup();
    let mut db = example_db();
    let mut source = db.iter_sources().next().unwrap().unwrap();
    let before = source.reporef_list.clone();
    let repos: Vec<Repository> = db
        .iter_repositories()
        .filter_map(Result::ok)
        .take(2)
        .collect();
    for (i, repo) in repos.iter().enumerate() {
        let mut r = RepoRef::new();
        r.r#ref = repo.handle.clone();
        r.set_call_number(format!("6 M 41{i}"));
        r.set_media_type(SourceMediaType::from_value(SourceMediaType::BOOK));
        source.reporef_list.push(r);
    }
    let title = source.get_title().clone();
    once(&mut db, &format!("Edit Source ({title})"), |db| {
        edit::save_source(db, &mut source)
    });
    let saved = db
        .get_source_from_handle(source.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.reporef_list.len(), before.len() + 2);
    assert_eq!(
        saved.reporef_list.last().unwrap().get_call_number(),
        "6 M 411"
    );
    assert!(db.undo().unwrap());
    let undone = db
        .get_source_from_handle(source.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(undone.reporef_list, before);
}

/// D20: a new repository with an address and an internet link.
#[test]
fn repository_with_address_and_link() {
    setup();
    let mut db = example_db();
    let mut repo = Repository::new();
    repo.set_name("Synthetic archives".into());
    let mut address = Address::new();
    address.street = "4 Register Lane".into();
    address.city = "Port Synth".into();
    address.postal = "29990".into();
    repo.address_list.push(address);
    let mut url = Url::new();
    url.set_type(UrlType::from_value(UrlType::WEB_HOME));
    url.set_path("https://archives.example".into());
    url.set_description("Home".into());
    repo.urls.push(url);
    once(&mut db, "Add Repository (Synthetic archives)", |db| {
        edit::save_repository(db, &mut repo)
    });
    let saved = db
        .get_repository_from_handle(repo.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(saved.address_list[0].city, "Port Synth");
    assert_eq!(saved.urls[0].get_path(), "https://archives.example");
    assert!(db.undo().unwrap());
    assert!(
        db.get_repository_from_handle(repo.handle.as_ref().unwrap())
            .is_err()
    );
}

/// D21: a media whose file is under the base media path gets a relative path and its MIME type; a missing file is refused as `EditMedia.save` refuses it; a person framing a region of it is listed with the region in percent.
#[test]
fn media_with_relative_path_and_region() {
    setup();
    let dir = TempDir::new("editors-media");
    std::fs::create_dir_all(dir.file("scans")).unwrap();
    let file = dir.file("scans/register-012.png");
    std::fs::write(&file, b"not really a picture").unwrap();
    let paths = MediaPaths {
        mediapath: Some(dir.0.to_string_lossy().into_owned()),
        save_path: None,
        env: FileEnv::from_process(),
    };
    let relative = edit::media_file_path(&paths, &file.to_string_lossy());
    assert_eq!(relative, "scans/register-012.png");

    let mut db = example_db();
    let mut media = Media::new();
    media.set_description("Synthetic register, f. 12".into());
    assert_eq!(
        dialog_title(edit::save_media(
            &mut db,
            &mut media.clone(),
            "scans/missing.png",
            &paths
        )),
        "There is no media matching the current path value!"
    );
    assert_eq!(
        dialog_title(edit::save_media(&mut db, &mut Media::new(), "", &paths)),
        "Cannot save media object"
    );
    once(
        &mut db,
        "Add Media Object (Synthetic register, f. 12)",
        |db| edit::save_media(db, &mut media, &relative, &paths),
    );
    assert_eq!(media.get_mime_type(), "image/png");
    assert_eq!(media.get_path(), "scans/register-012.png");
    let handle = media.handle.clone().unwrap();

    // A person framing a region of it.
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
    assert!(db.undo().unwrap());
    assert!(db.get_media_from_handle(&handle).is_err());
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

/// D17: a child's relationship to the father changed, saved as "Edit Family"; the children sorted by birth.
#[test]
fn family_child_relation() {
    setup();
    let mut db = example_db();
    let mut family = db
        .iter_families()
        .filter_map(Result::ok)
        .find(|f| f.get_child_ref_list().len() >= 3)
        .unwrap();
    let before = family.get_child_ref_list()[0].clone();
    assert_eq!(
        next_relation(before.get_father_relation()).value(),
        ChildRefType::ADOPTED
    );
    let mut refs = family.get_child_ref_list().clone();
    refs[0].set_father_relation(ChildRefType::from_value(ChildRefType::ADOPTED));
    family.set_child_ref_list(refs);
    once(&mut db, "Edit Family", |db| {
        edit::save_family(db, &mut family)
    });
    let saved = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(
        saved.get_child_ref_list()[0].get_father_relation().value(),
        ChildRefType::ADOPTED
    );
    assert!(db.undo().unwrap());
    let undone = db
        .get_family_from_handle(family.handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(undone.get_child_ref_list()[0], before);

    // Sort by birth: the keys of `column_birth_sort` in order, and a stable sort.
    let sorted = edit::children_by_birth(&db, undone.get_child_ref_list());
    assert_eq!(sorted.len(), undone.get_child_ref_list().len());
    let keys: Vec<i64> = sorted
        .iter()
        .map(|r| {
            let p = db
                .get_person_from_handle(r.r#ref.as_ref().unwrap())
                .unwrap();
            edit::birth_sort_value(&db, &p)
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0] <= w[1]), "{keys:?}");
}

/// Tags: one created as `EditTag` creates it, then set on a note; each its own transaction.
#[test]
fn tags_created_and_set() {
    setup();
    let mut db = example_db();
    let tags = db.get_number_of_tags();
    assert_eq!(
        dialog_title({
            let mut blank = edit::new_tag(&db, "  ");
            edit::save_new_tag(&mut db, &mut blank)
        }),
        "Cannot save tag"
    );
    let mut tag = edit::new_tag(&db, "To check");
    assert_eq!(tag.get_priority(), tags as i64);
    once(&mut db, "Add Tag (To check)", |db| {
        edit::save_new_tag(db, &mut tag)
    });
    let handle = tag.handle.clone().unwrap();
    let mut note = db.iter_notes().next().unwrap().unwrap();
    note.tag_list.push(handle.clone());
    once(&mut db, "Edit Note", |db| edit::save_note(db, &mut note));
    assert!(
        db.get_note_from_handle(note.handle.as_ref().unwrap())
            .unwrap()
            .tag_list
            .contains(&handle)
    );
    assert!(db.undo().unwrap());
    assert!(db.undo().unwrap());
    assert_eq!(db.get_number_of_tags(), tags);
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

/// Undo the last change through Edit > Undo, after checking its label.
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
    assert!(editor.read_with(&cx, |e, _| e.child_row(&child).is_some()));
    editor.update(&mut cx, |e, cx| e.cycle_relation(0, true, cx));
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

/// A note made from the family editor's notes section comes back into that section.
#[gpui::test]
async fn new_note_from_a_section(cx: &mut TestAppContext) {
    let (workspace, mut cx, _dir) = open(cx, "editors-section").await;
    let handle = first(&workspace, &cx, ObjKey::Family);
    workspace.update_in(&mut cx, |ws, window, cx| {
        ws.open_object(ObjKey::Family, &handle, window, cx)
    });
    let family: Entity<FamilyEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Family(e)) => e.clone(),
        _ => panic!("no family editor"),
    });
    family.update(&mut cx, |_, cx| {
        cx.emit(SectionRequest::New(ObjKey::Note, NoteType::FAMILY))
    });
    cx.run_until_parked();
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 2);
    let note: Entity<NoteEditor> = workspace.read_with(&cx, |ws, _| match ws.editor() {
        Some(OpenEditor::Note(e)) => e.clone(),
        _ => panic!("no note editor"),
    });
    assert_eq!(
        note.read_with(&cx, |e, cx| e.note(cx).get_type().value()),
        NoteType::FAMILY
    );
    note.update_in(&mut cx, |e, window, cx| {
        e.set_text("Witnesses: synthetic.", window, cx)
    });
    save(&note, &mut cx);
    assert_eq!(workspace.read_with(&cx, |ws, _| ws.editor_depth()), 1);
    save(&family, &mut cx);
    workspace.read_with(&cx, |ws, _| {
        let db = &ws.tree().unwrap().db;
        let f = db.get_family_from_handle(&handle).unwrap();
        let last = db
            .get_note_from_handle(f.note_list.last().unwrap())
            .unwrap();
        assert_eq!(last.get(), "Witnesses: synthetic.");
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
    use saga_app::record_editor::Suggest;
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
