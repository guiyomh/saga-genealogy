//! Port of gramps/plugins/drawreport/ancestortree.py: the ancestor tree (`ancestor_chart`).
//!
//! The selection and content are Gramps': the walk (`MakeAncestorTree` on `AscendPerson`), the text of each box (`CalcItems`), the levels Gramps gives the boxes (`do_y_indx`, the siblings of `do_sibs`), the lines, the title and the note, recorded as [`Canvas`] the way `libtreebase`'s canvas holds them before drawing. The layout and drawing are Saga's (`port/notes.md`, M8): [`chart`] turns the canvas into a `saga_chart` tree chart, tidy when Gramps compresses the tree, on Gramps' slots when it does not. `MakeReport`, `LRTransform` and the scaling of the styles only placed Gramps' boxes in centimetres, and are not ported.

use std::collections::HashMap;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_chart::style::{Accent, Direction, LineKind};
use saga_chart::tree::{BoxKind, ChartBox, Corner, Layout, Link, TreeChart};
use saga_model::person::Person;

use crate::docgen::textdoc::IndexMark;
use crate::docgen::{
    FONT_SANS_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
};
use crate::libs::recurse::{AscendHandler, AscendPerson, Index};
use crate::libs::substkeyword::{CalcLines, SubstError, SubstKeywords};
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_mark, pt2cm};
use crate::{tr, trc};

/// `LVL_GEN, LVL_INDX, LVL_Y`.
const LVL_GEN: usize = 0;
const LVL_INDX: usize = 1;
const LVL_Y: usize = 2;

/// `_BORN`, `_DIED`, `_MARR`: the abbreviations of the default display formats, in the language of the interface.
pub(crate) fn born() -> String {
    trc("b.", "birth abbreviation")
}
pub(crate) fn died() -> String {
    trc("d.", "death abbreviation")
}
pub(crate) fn marr() -> String {
    trc("m.", "marriage abbreviation")
}

/// `NoteType._DATAMAP`: the places of the note.
pub(crate) fn note_locals() -> Vec<(i64, String)> {
    vec![
        (0, tr("Top Left")),
        (1, tr("Top Right")),
        (2, tr("Bottom Left")),
        (3, tr("Bottom Right")),
    ]
}

/// `AncestorTreeOptions`. `name` is the report's id: `ancestor_chart`, or `ancestor_chart,BKI` in a book, which has no "Resize Page" option.
pub struct AncestorTreeOptions {
    pub name: String,
}

pub(crate) fn value_of(menu: &Menu, name: &str) -> PyValue {
    menu.get_option_by_name(name)
        .map(|o| o.get_value().clone())
        .unwrap_or(PyValue::None)
}

/// `__fillout_vals`: the choices of empty generations follow the number of generations.
fn fillout_vals(menu: &mut Menu) {
    let max_gen = value_of(menu, "maxgen").as_int().unwrap_or(1);
    let old_val = value_of(menu, "fill_out").as_int().unwrap_or(0);
    let mut item_list = vec![(
        PyValue::Int(0),
        tr("No generations of empty boxes for unknown ancestors"),
    )];
    if max_gen > 1 {
        item_list.push((
            PyValue::Int(1),
            tr("One Generation of empty boxes for unknown ancestors"),
        ));
    }
    for itr in 2..max_gen {
        item_list.push((
            PyValue::Int(itr),
            format!(
                "{itr}{}",
                tr(" Generations of empty boxes for unknown ancestors")
            ),
        ));
    }
    let len = item_list.len() as i64;
    menu.set_items("fill_out", item_list, false);
    if old_val + 2 > len {
        menu.set_value("fill_out", PyValue::Int(len - 2));
    }
}

/// `__check_blank`: blank pages are a choice only when the tree may span several pages.
pub(crate) fn check_blank(menu: &mut Menu) {
    let value = match menu.get_option_by_name("resize_page") {
        Some(onepage) => !onepage.get_value().truth(),
        None => true,
    };
    let off = value && value_of(menu, "scale_tree").as_int() != Some(2);
    menu.set_available("inc_blank", off);
}

pub(crate) fn follow(menu: &mut Menu, source: &'static str, target: &'static str) {
    let update = move |menu: &mut Menu| {
        let value = value_of(menu, source).truth();
        menu.set_available(target, value);
    };
    update(menu);
    menu.connect(source, Signal::ValueChanged, Rc::new(update));
}

impl OptionsClass for AncestorTreeOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Tree Options");
        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the tree"));
        menu.add_option(&category_name, "pid", pid);

        let mut siblings = MenuOption::boolean(&tr("Include siblings of the center person"), false);
        siblings.set_help(&tr(
            "Whether to only display the center person or all of his/her siblings too",
        ));
        menu.add_option(&category_name, "inc_siblings", siblings);

        let mut max_gen = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(10),
            PyValue::Int(1),
            PyValue::Int(50),
            PyValue::Int(1),
        );
        max_gen.set_help(&tr("The number of generations to include in the tree"));
        menu.add_option(&category_name, "maxgen", max_gen);

        let mut fillout =
            MenuOption::enumerated_list(&tr("Display unknown\ngenerations"), PyValue::Int(0));
        fillout.set_help(&tr(
            "The number of generations of empty boxes that will be displayed",
        ));
        menu.add_option(&category_name, "fill_out", fillout);
        menu.connect("maxgen", Signal::ValueChanged, Rc::new(fillout_vals));
        fillout_vals(menu);

        let mut compress = MenuOption::boolean(&tr("Compress tree"), true);
        compress.set_help(&tr(
            "Whether to remove any extra blank spaces set aside for people that are unknown",
        ));
        menu.add_option(&category_name, "compress_tree", compress);

        let mut show_idx = MenuOption::boolean(&tr("Show Index"), false);
        show_idx.set_help(&tr("Display index of each person"));
        menu.add_option(&category_name, "show_idx", show_idx);
        let mut start_idx = MenuOption::number(
            &tr("Start Index"),
            PyValue::Int(1),
            PyValue::Int(1),
            PyValue::Int(50),
            PyValue::Int(1),
        );
        start_idx.set_help(&tr("The start index"));
        menu.add_option(&category_name, "start_idx", start_idx);
        // `_showidx_changed` is connected, not called: "Start Index" stays available until "Show Index" changes.
        menu.connect(
            "show_idx",
            Signal::ValueChanged,
            Rc::new(|menu: &mut Menu| {
                let value = value_of(menu, "show_idx").truth();
                menu.set_available("start_idx", value);
            }),
        );

        let category_name = tr("Report Options");
        let mut title = MenuOption::enumerated_list(&tr("Report Title"), PyValue::Int(0));
        title.add_item(PyValue::Int(0), &tr("Do not include a title"));
        title.add_item(PyValue::Int(1), &tr("Include Report Title"));
        title.set_help(&tr("Choose a title for the report"));
        menu.add_option(&category_name, "report_title", title);

        let mut border = MenuOption::boolean(&tr("Include a border"), false);
        border.set_help(&tr("Whether to make a border around the report."));
        menu.add_option(&category_name, "inc_border", border);

        let mut prnnum = MenuOption::boolean(&tr("Include Page Numbers"), false);
        prnnum.set_help(&tr("Whether to print page numbers on each page."));
        menu.add_option(&category_name, "inc_pagenum", prnnum);

        let mut scale = MenuOption::enumerated_list(&tr("Scale tree to fit"), PyValue::Int(0));
        scale.add_item(PyValue::Int(0), &tr("Do not scale tree"));
        scale.add_item(PyValue::Int(1), &tr("Scale tree to fit page width only"));
        scale.add_item(
            PyValue::Int(2),
            &tr("Scale tree to fit the size of the page"),
        );
        scale.set_help(&tr(
            "Whether to scale the tree to fit a specific paper size",
        ));
        menu.add_option(&category_name, "scale_tree", scale);
        menu.connect("scale_tree", Signal::ValueChanged, Rc::new(check_blank));

        if !self.name.split(',').any(|part| part == "BKI") {
            let mut onepage = MenuOption::boolean(
                &tr(
                    "Resize Page to Fit Tree size\n\nNote: Overrides options in the 'Paper Option' tab",
                ),
                false,
            );
            onepage.set_help(&tr("Whether to resize the page to fit the size \nof the tree.  Note:  the page will have a \nnon standard size.\n\nWith this option selected, the following will happen:\n\nWith the 'Do not scale tree' option the page\n  is resized to the height/width of the tree\n\nWith 'Scale tree to fit page width only' the height of\n  the page is resized to the height of the tree\n\nWith 'Scale tree to fit the size of the page' the page\n  is resized to remove any gap in either height or width"));
            menu.add_option(&category_name, "resize_page", onepage);
            menu.connect("resize_page", Signal::ValueChanged, Rc::new(check_blank));
        }

        let mut blank = MenuOption::boolean(&tr("Include Blank Pages"), true);
        blank.set_help(&tr("Whether to include pages that are blank."));
        menu.add_option(&category_name, "inc_blank", blank);
        check_blank(menu);

        let category_name = tr("Report Options (2)");
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");

        let category_name = tr("Display");
        let born = born();
        let died = died();
        let marr = marr();
        let father = [
            "$n".to_owned(),
            format!("{born} $b"),
            format!("-{{{died} $d}}"),
        ];
        let mut disp = MenuOption::text(
            &tr("Father\nDisplay Format"),
            &father.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        disp.set_help(&tr("Display format for the fathers box."));
        menu.add_option(&category_name, "father_disp", disp);
        let mother = [
            "$n".to_owned(),
            format!("{born} $b"),
            format!("{marr} $m"),
            format!("-{{{died} $d}}"),
        ];
        let mut disp_mom = MenuOption::text(
            &tr("Mother\nDisplay Format"),
            &mother.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        disp_mom.set_help(&tr("Display format for the mothers box."));
        menu.add_option(&category_name, "mother_disp", disp_mom);

        let mut center_disp =
            MenuOption::enumerated_list(&tr("Center person uses\nwhich format"), PyValue::Int(0));
        center_disp.add_item(PyValue::Int(0), &tr("Use Fathers Display format"));
        center_disp.add_item(PyValue::Int(1), &tr("Use Mothers display format"));
        center_disp.set_help(&tr("The display format for the center person"));
        menu.add_option(&category_name, "center_uses", center_disp);

        let mut incmarr = MenuOption::boolean(&tr("Include Marriage box"), false);
        incmarr.set_help(&tr(
            "Whether to include a separate marital box in the report",
        ));
        menu.add_option(&category_name, "inc_marr", incmarr);
        let mut marrdisp =
            MenuOption::string(&tr("Marriage\nDisplay Format"), &format!("{marr} $m"));
        marrdisp.set_help(&tr("Display format for the marital box."));
        menu.add_option(&category_name, "marr_disp", marrdisp);
        follow(menu, "inc_marr", "marr_disp");

        let category_name = tr("Advanced");
        let mut repldisp = MenuOption::text(
            &tr("Replace Display Format:\n'Replace this'/' with this'"),
            &[],
        );
        repldisp.set_help(&tr("i.e.\nUnited States of America/U.S.A."));
        menu.add_option(&category_name, "replace_list", repldisp);

        let mut usenote = MenuOption::boolean(&tr("Include a note"), false);
        usenote.set_help(&tr("Whether to include a note on the report."));
        menu.add_option(&category_name, "inc_note", usenote);
        let mut notedisp = MenuOption::text(&tr("Note"), &[]);
        notedisp.set_help(&tr("Add a note\n\n$T inserts today's date"));
        menu.add_option(&category_name, "note_disp", notedisp);
        // `NoteType(0, 1)`: every place but the excluded value 1 (top right).
        let mut notelocal = MenuOption::enumerated_list(&tr("Note Location"), PyValue::Int(0));
        for (num, text) in note_locals().into_iter().filter(|(n, _)| *n != 1) {
            notelocal.add_item(PyValue::Int(num), &text);
        }
        notelocal.set_help(&tr("Where to place the note."));
        menu.add_option(&category_name, "note_place", notelocal);
        follow(menu, "inc_note", "note_place");

        let mut box_y_sf = MenuOption::number(
            &tr("inter-box scale factor"),
            PyValue::Float(1.00),
            PyValue::Float(0.10),
            PyValue::Float(2.00),
            PyValue::Float(0.01),
        );
        box_y_sf.set_help(&tr("Make the inter-box spacing bigger or smaller"));
        menu.add_option(&category_name, "box_Yscale", box_y_sf);
        let mut box_shadow_sf = MenuOption::number(
            &tr("box shadow scale factor"),
            PyValue::Float(1.00),
            PyValue::Float(0.00),
            PyValue::Float(2.00),
            PyValue::Float(0.01),
        );
        box_shadow_sf.set_help(&tr("Make the box shadow bigger or smaller"));
        menu.add_option(&category_name, "shadowscale", box_shadow_sf);

        crate::drawreport::chartstyle::add_chart_style_options(menu, Direction::Right);
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut font = FontStyle::new();
        font.set_size(9.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("AC2-Normal", &para_style);
        let box_shadow = pt2cm(font.get_size()) * 0.6;

        let mut font = FontStyle::new();
        font.set_size(9.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_description(&tr("The basic style used for the note display."));
        default_style.add_paragraph_style("AC2-Note", &para_style);

        let mut font = FontStyle::new();
        font.set_size(16.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_alignment(PARA_ALIGN_CENTER);
        para_style.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("AC2-Title", &para_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("AC2-Normal");
        graph_style.set_shadow(1, box_shadow);
        graph_style.set_fill_color((255, 255, 255));
        default_style.add_draw_style("AC2-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("AC2-Normal");
        graph_style.set_fill_color((255, 255, 255));
        default_style.add_draw_style("AC2-fam-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("AC2-Note");
        graph_style.set_fill_color((255, 255, 255));
        default_style.add_draw_style("AC2-note-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("AC2-Title");
        graph_style.set_color((0, 0, 0));
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_line_width(0.0);
        graph_style.set_description(&tr("Cannot edit this reference"));
        default_style.add_draw_style("AC2-Title-box", &graph_style);

        default_style.add_draw_style("AC2-line", &GraphicsStyle::new());
    }
}

/// A box of the canvas: `PersonBox` (`AC2-box`) or `FamilyBox` (`AC2-fam-box`).
#[derive(Debug, Clone, PartialEq)]
pub struct TreeBox {
    pub boxstr: &'static str,
    /// `(generation from 0, index)`, then the `y` level once placed.
    pub level: Vec<i64>,
    pub text: Vec<String>,
    /// `PersonBox.idx`: the index number, 0 when not shown; `None` for a family box.
    pub idx: Option<i64>,
    pub mark: Option<IndexMark>,
    /// The line this box draws, in [`Canvas::lines`].
    pub line_to: Option<usize>,
    /// The person shown, for the drawing.
    pub handle: Option<String>,
    /// For a person met before in the walk (pedigree collapse), the box of their first place.
    pub again_of: Option<usize>,
}

/// `LineBase`: from a child (or the centre person and their siblings) to their parents, as indices into [`Canvas::boxes`].
#[derive(Debug, Clone, PartialEq)]
pub struct TreeLine {
    pub start: Vec<usize>,
    pub end: Vec<usize>,
}

/// The title: `TitleA` ("Ancestor Graph for …") or `TitleN` (no title; its `mark_text` is the table of contents entry).
#[derive(Debug, Clone, PartialEq)]
pub struct Title {
    pub class: &'static str,
    pub text: String,
    pub mark_text: Option<String>,
}

/// What `begin_report` builds: the boxes in the canvas' order, the lines, the title and the note (its text and place).
#[derive(Debug, Clone, PartialEq)]
pub struct Canvas {
    pub boxes: Vec<TreeBox>,
    pub lines: Vec<TreeLine>,
    pub title: Title,
    pub note: Option<(Vec<String>, i64)>,
    /// The centre person's handle.
    pub center: String,
}

/// `GUIConnect.get_val` of a list of text lines.
pub(crate) fn lines_value(menu: &Menu, name: &str) -> Vec<String> {
    match value_of(menu, name) {
        PyValue::List(items) | PyValue::Tuple(items) => items.iter().map(PyValue::py_str).collect(),
        PyValue::Str(s) => vec![s],
        _ => Vec::new(),
    }
}

/// `CalcItems`: the text of each box.
struct CalcItems<'a> {
    calc_l: CalcLines<'a>,
    center_use: i64,
    disp_father: Vec<String>,
    disp_mother: Vec<String>,
    disp_marr: Vec<String>,
    blank_marriage: Vec<String>,
}

impl<'a> CalcItems<'a> {
    fn new(db: &'a dyn ReadDb, menu: &Menu, locale: &'a ReportLocale) -> Result<Self, SubstError> {
        let repl = lines_value(menu, "replace_list");
        let calc_l = CalcLines::new(db, &repl, locale, &locale.name_display);
        let disp_marr = vec![value_of(menu, "marr_disp").py_str()];
        let blank_marriage = calc_l.calc_lines(None, None, &disp_marr)?;
        Ok(CalcItems {
            calc_l,
            center_use: value_of(menu, "center_uses").as_int().unwrap_or(0),
            disp_father: lines_value(menu, "father_disp"),
            disp_mother: lines_value(menu, "mother_disp"),
            disp_marr,
            blank_marriage,
        })
    }

    fn calc_person(
        &self,
        index: (i64, i64),
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<Vec<String>, SubstError> {
        let working_lines = if index.1 % 2 == 0 || (index.1 == 1 && self.center_use == 0) {
            &self.disp_father
        } else {
            &self.disp_mother
        };
        if indi_handle.is_none() && fams_handle.is_none() {
            return self.calc_l.calc_lines(None, None, working_lines);
        }
        self.calc_l
            .calc_lines(indi_handle, fams_handle, working_lines)
    }

    fn calc_marriage(
        &self,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<Vec<String>, SubstError> {
        if indi_handle.is_none() && fams_handle.is_none() {
            return Ok(self.blank_marriage.clone());
        }
        self.calc_l
            .calc_lines(indi_handle, fams_handle, &self.disp_marr)
    }
}

/// `MakeAncestorTree`: the boxes and lines of the walk. Boxes are stored in the order they are made; `order` is the canvas' order.
struct MakeAncestorTree<'a> {
    database: &'a dyn ReadDb,
    boxes: Vec<TreeBox>,
    order: Vec<usize>,
    lines: Vec<TreeLine>,
    inlc_marr: bool,
    inc_sib: bool,
    compress_tree: bool,
    center_family: Option<String>,
    /// `self.lines`: the last box of each generation.
    last: Vec<Option<usize>>,
    start_idx: i64,
    max_generation: i64,
    calc_items: CalcItems<'a>,
    /// The first box of each person, for the references of pedigree collapse.
    first_box: HashMap<String, usize>,
    again: bool,
}

impl MakeAncestorTree<'_> {
    fn add_box(
        &mut self,
        level: Vec<i64>,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<usize, SubstError> {
        let index = (level[LVL_GEN], level[LVL_INDX]);
        let generation = index.0;
        if generation == 1 {
            self.center_family = fams_handle.map(str::to_owned);
        }
        if generation > self.max_generation {
            self.max_generation = generation;
        }
        let text = self
            .calc_items
            .calc_person(index, indi_handle, fams_handle)?;
        let mut idx = 0;
        if self.start_idx >= 0 {
            let gen_idx = self.start_idx * (1 << (generation - 1));
            let gen_off = index.1 - (1 << (generation - 1));
            idx = gen_idx + gen_off;
        }
        let mark = match indi_handle {
            Some(h) => {
                let person = self.database.get_person_from_handle(h)?;
                get_person_mark(self.database, Some(&person))?
            }
            None => None,
        };
        let id = self.boxes.len();
        let again_of = match indi_handle {
            Some(h) if self.again => self.first_box.get(h).copied(),
            _ => None,
        };
        if let Some(h) = indi_handle {
            self.first_box.entry(h.to_owned()).or_insert(id);
        }
        let mut level = level;
        level[LVL_GEN] -= 1;
        self.boxes.push(TreeBox {
            boxstr: "AC2-box",
            level,
            text,
            idx: Some(idx),
            mark,
            line_to: None,
            handle: indi_handle.map(str::to_owned),
            again_of,
        });
        self.order.push(id);
        let indx = generation as usize;
        if self.last.len() <= indx {
            self.last.resize(indx + 1, None);
        }
        self.last[indx] = Some(id);
        if indx > 1 {
            if let Some(child) = self.last[indx - 1] {
                let line = match self.boxes[child].line_to {
                    Some(line) => line,
                    None => {
                        self.lines.push(TreeLine {
                            start: vec![child],
                            end: Vec::new(),
                        });
                        let line = self.lines.len() - 1;
                        self.boxes[child].line_to = Some(line);
                        line
                    }
                };
                self.lines[line].end.push(id);
            }
        }
        Ok(id)
    }

    /// `y_index(x_level, index)`.
    fn y_index(&self, x_level: i64, index: i64) -> i64 {
        let tmp_y = index - (1_i64 << x_level);
        let delta = (1_i64 << self.max_generation) / (1_i64 << x_level);
        ((delta as f64 / 2.0) + (tmp_y * delta) as f64) as i64 - 1
    }

    /// `do_y_indx`.
    fn do_y_indx(&mut self) {
        let Some(&first) = self.order.first() else {
            return;
        };
        let level = &self.boxes[first].level;
        let mut min_y = self.y_index(level[LVL_GEN], level[LVL_INDX]);
        for i in self.order.clone() {
            let (generation, indx) = (self.boxes[i].level[LVL_GEN], self.boxes[i].level[LVL_INDX]);
            let y = if self.boxes[i].boxstr.contains("fam") {
                self.y_index(generation - 1, indx / 2)
            } else {
                self.y_index(generation, indx)
            };
            self.boxes[i].level.push(y);
            min_y = min_y.min(y);
        }
        if min_y > 0 {
            for i in &self.order {
                self.boxes[*i].level[LVL_Y] -= min_y;
            }
        }
        // `boxes.sort()`: stable, on the y level.
        let boxes = &self.boxes;
        self.order.sort_by_key(|i| boxes[*i].level[LVL_Y]);
        if !self.compress_tree {
            return;
        }
        let mut y_level = 0;
        let mut current_y = self.boxes[self.order[0]].level[LVL_Y];
        for i in self.order.clone() {
            let y_index = self.boxes[i].level[LVL_Y];
            if y_index > current_y {
                current_y = y_index;
                y_level += 1;
            }
            self.boxes[i].level[LVL_Y] = y_level;
        }
    }

    /// `do_sibs`. Where Gramps fails because the centre person has no line (one generation, or a parents' family without parents), Saga shows the siblings without a line (`port/notes.md`, M8).
    fn do_sibs(&mut self) -> Result<(), SubstError> {
        let Some(center_family) = self.center_family.clone().filter(|_| self.inc_sib) else {
            return Ok(());
        };
        let family = self.database.get_family_from_handle(&center_family)?;
        let mykids: Vec<String> = family
            .child_ref_list
            .iter()
            .filter_map(|c| c.r#ref.clone())
            .collect();
        if mykids.len() == 1 {
            return Ok(());
        }
        let Some(center) = self.last.get(1).copied().flatten() else {
            return Ok(());
        };
        if let Some(pos) = self.order.iter().position(|i| *i == center) {
            self.order.remove(pos);
        }
        let line = self.boxes[center].line_to;
        let level = self.boxes[center].level[LVL_Y];
        let n = mykids.len() as i64;
        let mut mv = level - n / 2 + (n + 1) % 2;
        if mv < 0 {
            for i in &self.order {
                self.boxes[*i].level[LVL_Y] -= mv;
            }
            mv = 0;
        }
        if let Some(line) = line {
            self.lines[line].start.clear();
        }
        let mut mee = None;
        for (rrr, kid) in mykids.iter().enumerate() {
            let id = self.add_box(vec![1, 1, mv + rrr as i64], Some(kid), Some(&center_family))?;
            if let Some(line) = line {
                self.lines[line].start.push(id);
            }
            mee = Some(id);
        }
        if let Some(mee) = mee {
            self.boxes[mee].line_to = line;
        }
        Ok(())
    }
}

impl AscendHandler for MakeAncestorTree<'_> {
    type Error = SubstError;

    fn add_person(
        &mut self,
        index: Index,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<(), SubstError> {
        self.again = false;
        self.add_box(vec![index.0, index.1], indi_handle, fams_handle)
            .map(|_| ())
    }

    fn add_person_again(
        &mut self,
        index: Index,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<(), SubstError> {
        self.again = true;
        let result = self.add_box(vec![index.0, index.1], indi_handle, fams_handle);
        self.again = false;
        result.map(|_| ())
    }

    fn add_marriage(
        &mut self,
        index: Index,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<(), SubstError> {
        if !self.inlc_marr {
            return Ok(());
        }
        let text = self.calc_items.calc_marriage(indi_handle, fams_handle)?;
        self.boxes.push(TreeBox {
            boxstr: "AC2-fam-box",
            level: vec![index.0 - 1, index.1],
            text,
            idx: None,
            mark: None,
            line_to: None,
            handle: None,
            again_of: None,
        });
        self.order.push(self.boxes.len() - 1);
        Ok(())
    }
}

pub(crate) fn report_error(err: impl std::fmt::Display) -> ReportError {
    ReportError::new(&err.to_string(), "")
}

/// `AncestorTree.begin_report`, up to the canvas: the walk, the levels, the title and the note. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale.
pub fn make_canvas(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
) -> Result<Canvas, ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let maxgen = get_int("maxgen");
    let fill_out = get_int("fill_out");
    let pid = value_of(menu, "pid").py_str();
    let start_idx = if value_of(menu, "show_idx").truth() {
        get_int("start_idx")
    } else {
        -1
    };
    let calc_items = CalcItems::new(database, menu, locale).map_err(report_error)?;
    let mut tree = MakeAncestorTree {
        database,
        boxes: Vec::new(),
        order: Vec::new(),
        lines: Vec::new(),
        inlc_marr: value_of(menu, "inc_marr").truth(),
        inc_sib: value_of(menu, "inc_siblings").truth(),
        compress_tree: value_of(menu, "compress_tree").truth(),
        center_family: None,
        last: vec![None; maxgen.max(0) as usize + 1],
        start_idx,
        max_generation: 0,
        calc_items,
        first_box: HashMap::new(),
        again: false,
    };
    // `MakeAncestorTree.start(person_id)`.
    let center = database
        .get_person_from_gramps_id(&pid)
        .map_err(report_error)?
        .ok_or_else(|| {
            ReportError::new(
                &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                "",
            )
        })?;
    let center_h = center.handle.clone().unwrap_or_default();
    let mut walk = AscendPerson::new(database, maxgen, fill_out);
    walk.recurse(&mut tree, &center_h).map_err(report_error)?;
    tree.do_y_indx();
    tree.do_sibs().map_err(report_error)?;

    let title = if get_int("report_title") != 0 {
        let name = locale.name_display.display(&center).map_err(report_error)?;
        Title {
            class: "TitleA",
            text: locale.tr("Ancestor Graph for %s").replacen("%s", &name, 1),
            mark_text: None,
        }
    } else {
        Title {
            class: "TitleN",
            text: String::new(),
            mark_text: Some(locale.tr("Ancestor Graph")),
        }
    };
    let note = if value_of(menu, "inc_note").truth() {
        let subst = SubstKeywords::new(database, locale, &locale.name_display, None, None)
            .map_err(report_error)?;
        let text = subst
            .replace_and_clean(&lines_value(menu, "note_disp"))
            .map_err(report_error)?;
        Some((text, get_int("note_place")))
    } else {
        None
    };

    // The boxes in the canvas' order, the lines and the references following them.
    let position: HashMap<usize, usize> = tree
        .order
        .iter()
        .enumerate()
        .map(|(pos, id)| (*id, pos))
        .collect();
    let boxes = tree
        .order
        .iter()
        .map(|id| {
            let mut b = tree.boxes[*id].clone();
            b.again_of = b.again_of.and_then(|a| position.get(&a).copied());
            b
        })
        .collect();
    let lines = tree
        .lines
        .iter()
        .map(|l| TreeLine {
            start: l
                .start
                .iter()
                .filter_map(|i| position.get(i).copied())
                .collect(),
            end: l
                .end
                .iter()
                .filter_map(|i| position.get(i).copied())
                .collect(),
        })
        .collect();
    Ok(Canvas {
        boxes,
        lines,
        title,
        note,
        center: center_h,
    })
}

pub(crate) fn accent(database: &dyn ReadDb, handle: Option<&str>) -> Accent {
    let gender = handle.and_then(|h| database.get_person_from_handle(h).ok());
    match gender.map(|p| p.gender) {
        Some(Person::MALE) => Accent::Male,
        Some(Person::FEMALE) => Accent::Female,
        _ => Accent::Unknown,
    }
}

/// The canvas as a Saga tree chart: generations as columns, the tidy layout when Gramps compresses the tree and Gramps' slots when it does not, the index number above each box (with, for a person met again, the number of their first box), the title and the note.
pub fn chart(
    canvas: &Canvas,
    database: &dyn ReadDb,
    menu: &Menu,
    direction: Direction,
) -> TreeChart {
    let compress = value_of(menu, "compress_tree").truth();
    // The box each box hangs from: the centre person for the parents of a line that starts at the centre and their siblings, the child for a family box.
    let mut parent: Vec<Option<usize>> = vec![None; canvas.boxes.len()];
    let center_of = |line: &TreeLine| -> Option<usize> {
        line.start
            .iter()
            .copied()
            .find(|s| canvas.boxes[*s].handle.as_deref() == Some(canvas.center.as_str()))
            .or(line.start.first().copied())
    };
    for line in &canvas.lines {
        if let Some(child) = center_of(line) {
            for end in &line.end {
                parent[*end] = Some(child);
            }
        }
    }
    // A family box hangs from the person box of the child it is the parents' marriage of.
    let mut person_at: HashMap<(i64, i64), usize> = HashMap::new();
    for (i, b) in canvas.boxes.iter().enumerate() {
        if b.idx.is_some() {
            let key = (b.level[LVL_GEN], b.level[LVL_INDX]);
            let is_center = b.handle.as_deref() == Some(canvas.center.as_str());
            if !person_at.contains_key(&key) || is_center {
                person_at.insert(key, i);
            }
        }
    }
    for (i, b) in canvas.boxes.iter().enumerate() {
        if b.idx.is_none() {
            parent[i] = person_at
                .get(&(b.level[LVL_GEN] - 1, b.level[LVL_INDX] / 2))
                .copied();
        }
    }
    let boxes = canvas
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let label = match (b.idx, b.again_of) {
                (Some(idx), Some(first)) if idx > 0 => {
                    let first_idx = canvas.boxes[first].idx.unwrap_or(0);
                    Some(format!("{idx} → {first_idx}"))
                }
                (Some(idx), _) if idx > 0 => Some(idx.to_string()),
                _ => None,
            };
            let kind = match b.idx {
                Some(_) => BoxKind::Person(accent(database, b.handle.as_deref())),
                None => BoxKind::Family,
            };
            ChartBox {
                id: format!("B{i}"),
                column: b.level[LVL_GEN].max(0) as usize,
                parent: parent[i],
                attach: None,
                mirrored: false,
                kind,
                lines: b.text.clone(),
                label,
                slot: b.level.get(LVL_Y).copied().unwrap_or(0) as f32,
                image: None,
            }
        })
        .collect();
    let links = canvas
        .lines
        .iter()
        .filter(|l| !l.end.is_empty())
        .map(|l| Link {
            from: l.start.clone(),
            to: l.end.clone(),
            kind: LineKind::Birth,
        })
        .collect();
    let note = canvas.note.as_ref().map(|(text, place)| {
        let corner = match place {
            0 => Corner::TopLeft,
            1 => Corner::TopRight,
            2 => Corner::BottomLeft,
            _ => Corner::BottomRight,
        };
        (text.clone(), corner)
    });
    TreeChart {
        boxes,
        links,
        title: (!canvas.title.text.is_empty()).then(|| canvas.title.text.clone()),
        note,
        layout: if compress {
            Layout::Tidy
        } else {
            Layout::Slots
        },
        direction,
    }
}

/// `AncestorTree(database, options, user)` then `begin_report`, and the chart Saga draws: the report's locale (`trans`), its date and name formats, its database behind the privacy and living proxies, the canvas and the chart. `name_formats` are the tree's own name formats, `image_of` reads a media file for the portraits. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
    image_of: &dyn Fn(&str) -> Option<saga_chart::scene::Image>,
) -> Result<(Canvas, TreeChart), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    // `set_locale`, `run_date_format_option`, then the proxies (the living one takes the report's locale), then `run_name_format_option`.
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");
        let canvas = make_canvas(db, menu, locale)?;
        let direction = crate::drawreport::chartstyle::direction_of(menu, Direction::Right);
        let mut chart = chart(&canvas, db, menu, direction);
        crate::drawreport::chartstyle::add_portraits(
            &mut chart,
            canvas.boxes.iter().map(|b| b.handle.as_deref()),
            db,
            menu,
            image_of,
        );
        Ok((canvas, chart))
    })
}
