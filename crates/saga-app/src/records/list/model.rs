//! What a list shows, without GPUI: its columns, its rows, the detail of a row, and the [`ListModel`] that gives them.

use std::collections::HashMap;
use std::path::PathBuf;

use saga_calc::filters::GenericFilter;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_usecases::media_names::MediaUse;

use crate::i18n::tr;
use crate::places::place_map;
use crate::ui::empty_state::EmptyState;

/// The most lines a section of the detail panel lists; its count says how many there are.
pub const DETAIL_LINES: usize = 50;

/// A column of a list.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    /// The header.
    pub title: String,
    /// The width in pixels; `None` shares the room left between such columns.
    pub width: Option<f32>,
    /// Shown by default (Gramps' `columns.visible`); the others are offered by "Columns".
    pub visible: bool,
}

impl Column {
    pub fn new(title: String, width: Option<f32>) -> Self {
        Column {
            title,
            width,
            visible: true,
        }
    }

    /// A column hidden by default.
    pub fn hidden(title: String, width: Option<f32>) -> Self {
        Column {
            title,
            width,
            visible: false,
        }
    }
}

/// A row of a list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    /// The object's handle.
    pub handle: Handle,
    /// One text per column.
    pub cells: Vec<String>,
    /// What the first column shows instead of its cell, when the parent row already says the rest (a source's title under its repository) or when the cell is empty (a citation without a page). The column sorts by it; a search reads the whole cell.
    pub label: Option<String>,
    /// One sort key per column, as Gramps' models sort (a date's sort value, a change time…); a missing or empty key sorts by the cell's text, by the collation of the locale (`glocale.sort_key`, as `FlatBaseModel` sorts).
    pub keys: Vec<String>,
    /// In a hierarchy: the depth (0 for the top) and the parent row's handle.
    pub depth: usize,
    pub parent: Option<Handle>,
    /// In a hierarchy: the row has children.
    pub has_children: bool,
    /// The kind of object of the row, when a list mixes kinds (the sources' hierarchy); `None` for the model's kind.
    pub kind: Option<ObjKey>,
    /// A heading that stands for no object ("No repository"): it opens and closes, it has no editor.
    pub group: bool,
    /// Bit `i` set when quick filter `i` keeps the row; filter 0 is "All" and keeps every row.
    pub flags: u64,
    /// A thumbnail to draw, for the media grid.
    pub thumb: Option<PathBuf>,
    /// What follows the first column's text, muted: who a citation's record is about.
    pub note: String,
    /// What its card in a grid shows, and what it is grouped and tagged by; `None` in a table.
    pub card: Option<Box<Card>>,
    /// The label of a shortcut that opens the row's editor: "+ record no." where several citations have the same view.
    pub hint: Option<String>,
}

/// The card of a row in a grid of thumbnails.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Card {
    /// The two lines under the picture.
    pub name: String,
    pub note: String,
    /// Why there is no picture; `None` while its thumbnail is made.
    pub missing: Option<String>,
    pub tags: Vec<Handle>,
    /// The group of the row in each order of [`ListModel::orders`].
    pub groups: Vec<Group>,
}

/// A group of cards under a heading.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Group {
    /// Its place among the groups, and that of the row in it.
    pub key: String,
    pub within: String,
    pub title: String,
}

/// A tag of the tree, to filter by.
#[derive(Debug, Clone, PartialEq)]
pub struct TagChoice {
    pub handle: Handle,
    pub name: String,
    pub color: Option<u32>,
    /// How many rows have it.
    pub count: usize,
}

impl Row {
    /// The text column `col` shows: the label for the first one when there is one, else the cell.
    pub fn text(&self, col: usize) -> &str {
        match &self.label {
            Some(label) if col == 0 => label,
            _ => self.cells.get(col).map(String::as_str).unwrap_or_default(),
        }
    }

    /// The sort key of column `col`: the model's key, else the collation key of the text shown.
    pub fn key(&self, col: usize) -> String {
        match self.keys.get(col).filter(|k| !k.is_empty()) {
            Some(key) => key.clone(),
            None => saga_calc::sagalocale::saga_locale().sort_key(self.text(col)),
        }
    }
}

/// A line of the detail panel: a text, a secondary text, and the object a click opens.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailLine {
    pub text: String,
    pub note: String,
    pub target: Option<(ObjKey, Handle)>,
    /// Other objects the line names, each with its own link: the person or family of an event.
    pub links: Vec<(String, (ObjKey, Handle))>,
}

/// A section of the detail panel: a title, a count when it lists objects, and its lines.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DetailSection {
    pub title: String,
    pub count: Option<usize>,
    pub lines: Vec<DetailLine>,
}

/// The detail panel of the selected row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Detail {
    /// The kind of object ("Event") and its Gramps ID.
    pub kind: String,
    pub id: String,
    /// The title and the line under it.
    pub title: String,
    pub subtitle: String,
    /// Label and value pairs.
    pub fields: Vec<(String, String)>,
    pub sections: Vec<DetailSection>,
    /// A point to show on a map, in decimal degrees: a place's coordinates.
    pub map: Option<(f64, f64)>,
    /// Web addresses that open in the browser: a citation's record, a repository's site.
    pub links: Vec<String>,
    /// The link whose record image can be downloaded into the tree (a citation's, `crate::media::record_image`).
    pub download: Option<String>,
    /// An image to show in the panel, and the media object a click opens: a citation's record.
    pub image: Option<(PathBuf, Handle)>,
    /// The citation of a record: the panel puts the record first, and the rest under "Details".
    pub record: Option<RecordCard>,
    /// A media object, which has its own panel.
    pub media: Option<MediaPanel>,
}

/// What the panel of a media object shows (a Saga addition): its image, who and what it is of, and what can be done with it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MediaPanel {
    pub name: String,
    pub note: String,
    /// The image to draw.
    pub picture: Option<PathBuf>,
    /// Without an image: why, and what to do about it.
    pub missing: Option<(String, String)>,
    /// Its file, when it is there.
    pub file: Option<PathBuf>,
    /// Its image is on the web only, and whether the site was asked for it already.
    pub web: Option<bool>,
    /// Its page on the web, and whether that is the site of an archive.
    pub page: Option<(String, bool)>,
    pub tags: Vec<Handle>,
    /// Who and what it illustrates.
    pub uses: Vec<MediaUse>,
}

/// What the panel of a citation shows of its record (a Saga addition).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RecordCard {
    /// The number of the record, `None` when the citation does not say it.
    pub number: Option<String>,
    /// Short facts: the view, the date, the confidence.
    pub tags: Vec<String>,
    /// Who the record is about, then its source.
    pub cards: Vec<RecordLink>,
}

/// A card of the panel: an icon, two lines, and the object a click opens.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordLink {
    pub icon: &'static str,
    pub title: String,
    pub note: String,
    pub target: (ObjKey, Handle),
}

/// A "+ New" button: its label, the kind of object it adds, and the object the new one goes in (a citation in its source).
#[derive(Debug, Clone, PartialEq)]
pub struct NewAction {
    pub label: String,
    pub key: ObjKey,
    pub parent: Option<(ObjKey, Handle)>,
}

/// A missing-thumbnail job: run on a background thread, it gives the thumbnails it made.
pub type ThumbJob = Box<dyn FnOnce() -> Vec<(Handle, PathBuf)> + Send>;

/// What a list shows: the model of one rail section, built from the database without GPUI.
pub trait ListModel {
    /// The title of the screen ("Events").
    fn title(&self) -> String;
    /// The tabs of the screen (Sources, Citations, Repositories), empty for none.
    fn tabs(&self) -> Vec<String> {
        Vec::new()
    }
    /// The tab shown.
    fn tab(&self) -> usize {
        0
    }
    /// Show another tab: the rows are loaded again.
    fn set_tab(&mut self, _tab: usize) {}
    /// The kind of object the rows of the tab shown are.
    fn key(&self) -> ObjKey;
    /// The columns of the tab shown, every column of Gramps' model in the order of its view's `columns.rank`.
    fn columns(&self) -> Vec<Column>;
    /// The labels of the quick filters; the first is "All". An empty label is of a filter that has nothing to show.
    fn filters(&self) -> Vec<String> {
        Vec::new()
    }
    /// The rows of the tab shown, in the model's order (a hierarchy in depth-first order).
    fn load(&mut self, db: &DbGeneric) -> Vec<Row>;
    /// The detail panel of the object `handle`.
    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail>;
    /// The label of the button that adds an object ("+ Event"), `None` for no button.
    fn new_label(&self) -> Option<String>;
    /// What the screen says when the tree has none of these objects.
    fn empty(&self) -> EmptyState;
    /// The "+ New" buttons for the selected row (`None` for none), the first one prominent: by default one, `new_label` for the model's kind.
    fn new_actions(&self, _selected: Option<&Row>) -> Vec<NewAction> {
        self.new_label()
            .map(|label| {
                vec![NewAction {
                    label,
                    key: self.key(),
                    parent: None,
                }]
            })
            .unwrap_or_default()
    }
    /// What the header says instead of the number of rows shown ("9 repositories · 396 sources · 660 citations"); `None` for the number.
    fn summary(&self, _rows: &[Row]) -> Option<String> {
        None
    }
    /// The rows of the tab shown can be ticked, to download the images of their citations (`crate::media::image_batch`), or to merge, delete or move places (`crate::places::places_view`).
    fn checkable(&self) -> bool {
        false
    }
    /// In a hierarchy, a tick takes the row alone, not the rows under it: a place is not the places it contains.
    fn checks_alone(&self) -> bool {
        false
    }
    /// How many places "Tidy the places" would look at, for the button that opens it; `None` where there is none (`crate::places::places_view`).
    fn places_to_tidy(&self) -> Option<usize> {
        None
    }
    /// How many groups of places look alike, and how many were set aside as different places (`crate::places::alike_view`).
    fn places_alike(&self) -> (usize, usize) {
        (0, 0)
    }
    /// The rows form a hierarchy (places).
    fn hierarchy(&self) -> bool {
        false
    }
    /// The rows are drawn as a grid of thumbnails (media).
    fn grid(&self) -> bool {
        false
    }
    /// The tab shown is a map of the rows (places): the places that have coordinates, by handle; `None` for a table.
    fn map_places(&self, _db: &DbGeneric) -> Option<HashMap<Handle, place_map::MapPlace>> {
        None
    }
    /// The tab shown is not of rows: where the ancestors of a person lived (places, `crate::places::migration_view`).
    fn shows_migrations(&self) -> bool {
        false
    }
    /// The fields of Gramps' sidebar filter of the tab shown, the choices of "+ Rule".
    fn rule_fields(&self) -> Vec<String> {
        Vec::new()
    }
    /// Gramps' sidebar filter (`get_filter`) with these fields filled: `(field, text)`.
    fn rule_filter(&self, _rules: &[(usize, String)]) -> Option<GenericFilter> {
        None
    }
    /// How many media have an image on the web, to download into the media folder (the media list).
    fn web_images(&self) -> usize {
        0
    }
    /// How many media of records have no tag "Record" yet (the media list).
    fn records_to_tag(&self) -> usize {
        0
    }
    /// The tags of the tree to filter by, and how many rows have none; empty where the tags are not a filter.
    fn tags(&self) -> &[TagChoice] {
        &[]
    }
    fn untagged(&self) -> usize {
        0
    }
    /// The orders of the grid, each with its groups (`Card::groups`).
    fn orders(&self) -> Vec<String> {
        Vec::new()
    }
    /// What the text filter says while it is empty.
    fn placeholder(&self) -> String {
        tr("Filter")
    }
    /// "+ New" adds files (the media list) rather than opening an editor.
    fn adds_files(&self) -> bool {
        false
    }
    /// The thumbnails the last `load` found missing, to make on a background thread.
    fn missing_thumbs(&mut self) -> Option<ThumbJob> {
        None
    }
}
