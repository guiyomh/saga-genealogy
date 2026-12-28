//! The notes list (D16): port of the columns, texts and sort keys of gramps/gui/views/treemodels/notemodel.py (`NoteModel`), of the columns, default columns and actions of gramps/plugins/view/noteview.py (`NoteView`), and of the fields of gramps/gui/filters/sidebar/_notesidebarfilter.py (`NoteSidebarFilter.get_filter`).
//!
//! Saga additions (`port/notes.md`, M7, batch 10): the quick filters by note type, and the detail panel with the whole text and what the note is attached to (Gramps' "Note Backlinks" gramplet).

use saga_calc::filters::{GenericFilter, Namespace};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::notetype::NoteType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;

use crate::i18n::{gramps, tr};
use crate::records::list_view::{
    self, Column, Detail, DetailSection, ListModel, Row, change_key, change_text, field_text,
    private_text, tag_map, tag_names,
};
use crate::ui::empty_state::EmptyState;

/// The quick filters' note types, after "All types".
const TYPES: [i32; 3] = [NoteType::RESEARCH, NoteType::TRANSCRIPT, NoteType::PERSON];

/// `NoteModel.column_preview`: the text on one line, its blanks collapsed, cut at 80 characters with "...".
pub fn preview(text: &str) -> String {
    let note = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if note.chars().count() > 80 {
        let cut: String = note.chars().take(80).collect();
        format!("{cut}...")
    } else {
        note
    }
}

/// The model of the notes list.
#[derive(Default)]
pub struct NoteList;

/// The model of this list: the rail entry is enabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    Some(Box::new(NoteList))
}

impl ListModel for NoteList {
    fn title(&self) -> String {
        gramps("Notes")
    }

    fn key(&self) -> ObjKey {
        ObjKey::Note
    }

    /// `NoteView.COLUMNS` in the order of `columns.rank`, with `columns.visible` and `columns.size`.
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::new(tr("Preview"), None),
            Column::new(gramps("ID"), Some(75.)),
            Column::new(gramps("Type"), Some(100.)),
            Column::hidden(gramps("Private"), Some(40.)),
            Column::hidden(gramps("Tags"), Some(100.)),
            Column::hidden(tr("Last Changed"), Some(150.)),
        ]
    }

    fn filters(&self) -> Vec<String> {
        let mut out = vec![tr("All types")];
        out.extend(TYPES.iter().map(|&t| NoteType::from_value(t).to_string()));
        out
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let mut types = list_view::TypeTexts::default();
        db.iter_notes()
            .filter_map(Result::ok)
            .filter_map(|note| {
                let handle = note.handle.clone()?;
                let value = note.r#type.value();
                let flags = list_view::flags(&TYPES.map(|t| t == value));
                Some(Row {
                    handle,
                    cells: vec![
                        preview(&note.get()),
                        note.get_saga_id().cloned().unwrap_or_default(),
                        types.get(&note.r#type),
                        private_text(note.private),
                        tag_names(&tags, &note.tag_list),
                        change_text(note.change),
                    ],
                    keys: vec![
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        change_key(note.change),
                    ],
                    flags,
                    ..Row::default()
                })
            })
            .collect()
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let note = db.get_note_from_handle(handle).ok()?;
        let tags = tag_map(db);
        let mut fields = vec![(gramps("Text"), note.get())];
        let tag_text = tag_names(&tags, &note.tag_list);
        if !tag_text.is_empty() {
            fields.push((gramps("Tags"), tag_text));
        }
        let sections: Vec<DetailSection> = vec![list_view::backlink_section(
            db,
            tr("Attached to"),
            handle,
            None,
        )];
        Some(Detail {
            record: None,
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Note"),
            id: note.get_saga_id().cloned().unwrap_or_default(),
            title: note.r#type.to_string(),
            subtitle: String::new(),
            fields,
            sections,
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Note"))
    }

    fn empty(&self) -> EmptyState {
        EmptyState {
            title: tr("No note yet"),
            text: tr(
                "Notes keep transcriptions, research leads and anything else worth writing down.",
            ),
            action: Some(tr("+ Note")),
            steps: Vec::new(),
        }
    }

    /// `NoteSidebarFilter`'s fields: ID, Text, Type, Tag, Custom filter.
    fn rule_fields(&self) -> Vec<String> {
        vec![
            gramps("ID"),
            gramps("Text"),
            gramps("Type"),
            gramps("Tag"),
            tr("Custom filter"),
        ]
    }

    /// `NoteSidebarFilter.get_filter`: `RegExpIdOf`, `HasNote([text, type])`, `HasTag`, `MatchesFilter`.
    fn rule_filter(&self, rules: &[(usize, String)]) -> Option<GenericFilter> {
        use saga_calc::filters::rules::note;
        if rules.is_empty() {
            return None;
        }
        let v = |f| field_text(rules, f);
        let mut filter = GenericFilter::new(Namespace::Note);
        if !v(0).is_empty() {
            filter.add_rule(note::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
        }
        let ntype = type_xml::<NoteType>(&v(2));
        filter.add_rule(note::hasnote::CLASS.new_rule(vec![v(1), ntype], false, false));
        if !v(3).is_empty() {
            filter.add_rule(note::HAS_TAG.new_rule(vec![v(3)], false, false));
        }
        if !v(4).is_empty() {
            filter.add_rule(note::MATCHES_FILTER.new_rule(vec![v(4)], false, false));
        }
        Some(filter)
    }
}

/// The `xml_str` of the type a sidebar's type entry names (`get_type().xml_str()`), empty for none.
pub fn type_xml<T: SagaType>(text: &str) -> String {
    if text.trim().is_empty() {
        String::new()
    } else {
        T::from_string(text.trim()).xml_str()
    }
}
