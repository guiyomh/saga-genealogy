//! Port of gramps/plugins/drawreport/descendtree.py: the descendant tree (`descend_chart`) and the family descendant tree (`family_descend_chart`).
//!
//! The selection and content are Gramps': the walk (`RecurseDown`, `MakePersonTree`, `MakeFamilyTree`), the text of each box (`GuiConnect.working_lines`, `CalcLines`), the levels Gramps gives the boxes (generation, then spouse level), the lines, the title and the note, recorded as [`Canvas`] the way `libtreebase`'s canvas holds them once `MakeReport` has run. The layout and drawing are Saga's (`port/notes.md`, M8): [`chart`] turns the canvas into a `saga_chart` tree chart in which a person and their marriages and spouses form one block. `MakeReport` placed Gramps' boxes in centimetres and is not ported, except what it changes in the canvas: the levels move one column left when the first column is empty, and the line of a family without children loses its placeholder box.
//!
//! Gramps 6.0.8 runs the person chart as the family chart: `MenuReportOptions` names the options after the report and the tree ("descend_chart Example"), and `DescendTreeOptions` and `GuiConnect` compare that name with "descend_chart". Saga compares the report's id, as Gramps means to (`port/notes.md`, M8).

use std::collections::HashSet;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_chart::style::{Direction, LineKind};
use saga_chart::tree::{BoxKind, ChartBox, Corner, Layout, Link, TreeChart};
use saga_model::person::Person;

use super::ancestortree::{
    Title, accent, born, check_blank, died, follow, lines_value, marr, note_locals, report_error,
    value_of,
};
use crate::docgen::textdoc::IndexMark;
use crate::docgen::{
    FONT_SANS_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
};
use crate::libs::substkeyword::{CalcLines, SubstError, SubstKeywords};
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{find_spouse, get_person_mark, pt2cm};
use crate::tr;

/// `_RPT_NAME`: the id of the person chart; every other id is the family chart.
const RPT_NAME: &str = "descend_chart";

/// `DescendTreeOptions`. `name` is the report's id: `descend_chart` or `family_descend_chart`, with `,BKI` in a book, which has no "Resize Page" option.
pub struct DescendTreeOptions {
    pub name: String,
}

impl DescendTreeOptions {
    fn is_person_chart(&self) -> bool {
        is_person_chart(&self.name)
    }
}

fn is_person_chart(name: &str) -> bool {
    name.split(',').next() == Some(RPT_NAME)
}

/// `__Title_enum`: the choices of title, which follow "Start with the parent(s)".
fn title_items(person_chart: bool, show_parents: bool) -> Vec<(PyValue, String)> {
    let mut items = vec![
        (PyValue::Int(0), tr("Do not include a title")),
        (
            PyValue::Int(1),
            tr("Descendant Chart for [selected person(s)]"),
        ),
    ];
    if !person_chart {
        items.push((
            PyValue::Int(2),
            tr("Family Chart for [names of chosen family]"),
        ));
        if show_parents {
            items.push((PyValue::Int(3), tr("Cousin Chart for [names of children]")));
        }
    }
    items
}

impl OptionsClass for DescendTreeOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let person_chart = self.is_person_chart();
        let category_name = tr("Tree Options");
        let pid = if person_chart {
            let mut pid = MenuOption::person(&tr("Report for"));
            pid.set_help(&tr("The main person for the report"));
            pid
        } else {
            let mut pid = MenuOption::family(&tr("Report for"));
            pid.set_help(&tr("The main family for the report"));
            pid
        };
        menu.add_option(&category_name, "pid", pid);

        let mut max_gen = MenuOption::number(
            &tr("Generations"),
            PyValue::Int(10),
            PyValue::Int(1),
            PyValue::Int(50),
            PyValue::Int(1),
        );
        max_gen.set_help(&tr("The number of generations to include in the tree"));
        menu.add_option(&category_name, "maxgen", max_gen);

        let mut max_spouse = MenuOption::number(
            &tr("Level of Spouses"),
            PyValue::Int(1),
            PyValue::Int(0),
            PyValue::Int(10),
            PyValue::Int(1),
        );
        max_spouse.set_help(&tr(
            "0=no Spouses, 1=include Spouses, 2=include Spouses of the spouse, etc",
        ));
        menu.add_option(&category_name, "maxspouse", max_spouse);

        let mut showparents =
            MenuOption::boolean(&tr("Start with the parent(s) of the selected first"), false);
        showparents.set_help(&tr(
            "Will show the parents, brother and sisters of the selected person.",
        ));
        menu.add_option(&category_name, "show_parents", showparents);

        let mut compresst = MenuOption::boolean(&tr("Compress tree"), false);
        compresst.set_help(&tr(
            "Whether to move people up, where possible, resulting in a smaller tree",
        ));
        menu.add_option(&category_name, "compress_tree", compresst);

        let mut bold = MenuOption::boolean(&tr("Bold direct descendants"), true);
        bold.set_help(&tr(
            "Whether to bold those people that are direct (not step or half) descendants.",
        ));
        menu.add_option(&category_name, "bolddirect", bold);

        let mut indspouce = MenuOption::boolean(&tr("Indent Spouses"), true);
        indspouce.set_help(&tr("Whether to indent the spouses in the tree."));
        menu.add_option(&category_name, "ind_spouse", indspouce);

        let category_name = tr("Report Options");
        let mut title = MenuOption::enumerated_list(&tr("Report Title"), PyValue::Int(0));
        for (value, text) in title_items(person_chart, false) {
            title.add_item(value, &text);
        }
        title.set_help(&tr("Choose a title for the report"));
        menu.add_option(&category_name, "report_title", title);
        menu.connect(
            "show_parents",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| {
                let show_parents = value_of(menu, "show_parents").truth();
                menu.set_items(
                    "report_title",
                    title_items(person_chart, show_parents),
                    false,
                );
            }),
        );

        let mut border = MenuOption::boolean(&tr("Include a border"), false);
        border.set_help(&tr("Whether to make a border around the report."));
        menu.add_option(&category_name, "inc_border", border);

        let mut prnnum = MenuOption::boolean(&tr("Include Page Numbers"), false);
        prnnum.set_help(&tr("Whether to include page numbers on each page."));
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

        // `__check_blank` is connected, not called: "Include Blank Pages" stays available until a scale option changes.
        let mut blank = MenuOption::boolean(&tr("Include Blank Pages"), true);
        blank.set_help(&tr("Whether to include pages that are blank."));
        menu.add_option(&category_name, "inc_blank", blank);

        let category_name = tr("Report Options (2)");
        stdoptions::add_name_format_option(menu, &category_name);
        stdoptions::add_private_data_option(menu, &category_name, true);
        stdoptions::add_living_people_option(
            menu,
            &category_name,
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);
        stdoptions::add_date_format_option(menu, &category_name, "trans");

        let category_name = tr("Display");
        let born = born();
        let died = died();
        let marr = marr();
        let person = [
            "$n".to_owned(),
            format!("{born} $b"),
            format!("-{{{died} $d}}"),
        ];
        let person: Vec<&str> = person.iter().map(String::as_str).collect();
        let mut disp = MenuOption::text(&tr("Descendant\nDisplay Format"), &person);
        disp.set_help(&tr("Display format for a descendant."));
        menu.add_option(&category_name, "descend_disp", disp);
        let mut sdisp = MenuOption::text(&tr("Spousal\nDisplay Format"), &person);
        sdisp.set_help(&tr("Display format for a spouse."));
        menu.add_option(&category_name, "spouse_disp", sdisp);

        let mut incmarr = MenuOption::boolean(&tr("Include Marriage box"), true);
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
        let mut notelocal = MenuOption::enumerated_list(&tr("Note Location"), PyValue::Int(2));
        for (num, text) in note_locals() {
            notelocal.add_item(PyValue::Int(num), &text);
        }
        notelocal.set_help(&tr("Where to place the note."));
        menu.add_option(&category_name, "note_place", notelocal);
        follow(menu, "inc_note", "note_place");

        let mut box_y_sf = MenuOption::number(
            &tr("inter-box Y scale factor"),
            PyValue::Float(1.00),
            PyValue::Float(0.10),
            PyValue::Float(2.00),
            PyValue::Float(0.01),
        );
        box_y_sf.set_help(&tr("Make the inter-box Y bigger or smaller"));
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
        font.set_size(16.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_alignment(PARA_ALIGN_CENTER);
        para_style.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("CG2-Title", &para_style);

        let mut font = FontStyle::new();
        font.set_size(9.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("CG2-Normal", &para_style);
        let box_shadow = pt2cm(font.get_size()) * 0.6;

        font.set_bold(1);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_description(&tr("The bold style used for the text display."));
        default_style.add_paragraph_style("CG2-Bold", &para_style);

        let mut font = FontStyle::new();
        font.set_size(9.0);
        font.set_type_face(FONT_SANS_SERIF);
        let mut para_style = ParagraphStyle::new();
        para_style.set_font(&font);
        para_style.set_description(&tr("The basic style used for the note display."));
        default_style.add_paragraph_style("CG2-Note", &para_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("CG2-Title");
        graph_style.set_color((0, 0, 0));
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_line_width(0.0);
        graph_style.set_description(&tr("Cannot edit this reference"));
        default_style.add_draw_style("CG2-Title-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("CG2-Normal");
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_description(&tr("The style for the marriage box."));
        default_style.add_draw_style("CG2-fam-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("CG2-Normal");
        graph_style.set_shadow(1, box_shadow);
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_description(&tr("The style for the spouse box."));
        default_style.add_draw_style("CG2-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("CG2-Bold");
        graph_style.set_shadow(1, box_shadow);
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_description(&tr("The style for the direct descendant box."));
        default_style.add_draw_style("CG2b-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_paragraph_style("CG2-Note");
        graph_style.set_fill_color((255, 255, 255));
        graph_style.set_description(&tr("The style for the note box."));
        default_style.add_draw_style("CG2-note-box", &graph_style);

        let mut graph_style = GraphicsStyle::new();
        graph_style.set_description(&tr("The style for the connection lines and report border."));
        default_style.add_draw_style("CG2-line", &graph_style);
    }
}

/// A box of the canvas: `PersonBox` (`CG2-box`, `CG2b-box` when bold) or `FamilyBox` (`CG2-fam-box`).
#[derive(Debug, Clone, PartialEq)]
pub struct DescendBox {
    pub boxstr: &'static str,
    /// `(generation, spouse level)`: 0 for a descendant, 1 for their marriage and spouse, 2 for the spouse's other marriages, and so on.
    pub level: [i64; 2],
    pub text: Vec<String>,
    pub mark: Option<IndexMark>,
    /// The line this box draws, in [`Canvas::lines`].
    pub line_to: Option<usize>,
    /// The person shown, for the drawing.
    pub handle: Option<String>,
}

/// `LineBase`: from a family (its first box, then its other members when `add_family` made it) to the children, as indices into [`Canvas::boxes`].
#[derive(Debug, Clone, PartialEq)]
pub struct DescendLine {
    pub start: Vec<usize>,
    pub end: Vec<usize>,
}

/// What `begin_report` builds: the boxes in the canvas' order, the lines in the order of the boxes that draw them, the title and the note (its text and place).
#[derive(Debug, Clone, PartialEq)]
pub struct Canvas {
    pub boxes: Vec<DescendBox>,
    pub lines: Vec<DescendLine>,
    pub title: Title,
    pub note: Option<(Vec<String>, i64)>,
}

/// The working lines of `GuiConnect.working_lines`.
struct Formats {
    descend: Vec<String>,
    spouse: Vec<String>,
    marr: Vec<String>,
}

/// `RecurseDown` with `MakePersonTree` and `MakeFamilyTree`: the boxes and lines of the walk, in the order they are made.
struct RecurseDown<'a> {
    database: &'a dyn ReadDb,
    calc: CalcLines<'a>,
    formats: Formats,
    boxes: Vec<DescendBox>,
    lines: Vec<DescendLine>,
    /// Family handles, and the person handles `MakeFamilyTree` marks as done.
    families_seen: HashSet<String>,
    do_parents: bool,
    max_generations: i64,
    max_spouses: i64,
    inlc_marr: bool,
    bold_direct: bool,
    bold_now: i64,
}

impl RecurseDown<'_> {
    /// `GuiConnect.working_lines`.
    fn working_lines(&self, boxstr: &str, level: [i64; 2], father: bool) -> &[String] {
        if boxstr == "CG2-fam-box" {
            &self.formats.marr
        } else if level[1] > 0 || (level[0] == 0 && father) {
            &self.formats.spouse
        } else {
            &self.formats.descend
        }
    }

    fn add_person_box(
        &mut self,
        level: [i64; 2],
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
        father: Option<usize>,
    ) -> Result<usize, SubstError> {
        let mut boxstr = "CG2-box";
        if level[1] == 0 && self.bold_direct && self.bold_now != 0 {
            if self.bold_now == 1 {
                self.bold_now = 0;
            }
            boxstr = "CG2b-box";
        }
        let id = self.boxes.len();
        if let Some(f) = father
            && level[1] == 0
            && level[0] != self.boxes[f].level[0]
        {
            let line = match self.boxes[f].line_to {
                Some(line) => line,
                None => {
                    self.lines.push(DescendLine {
                        start: vec![f],
                        end: Vec::new(),
                    });
                    self.boxes[f].line_to = Some(self.lines.len() - 1);
                    self.lines.len() - 1
                }
            };
            self.lines[line].end.push(id);
        }
        let text = self.calc.calc_lines(
            indi_handle,
            fams_handle,
            self.working_lines(boxstr, level, father.is_some()),
        )?;
        let mark = match indi_handle {
            Some(h) => {
                let person = self.database.get_person_from_handle(h)?;
                get_person_mark(self.database, Some(&person))?
            }
            None => None,
        };
        self.boxes.push(DescendBox {
            boxstr,
            level,
            text,
            mark,
            line_to: None,
            handle: indi_handle.map(str::to_owned),
        });
        Ok(id)
    }

    fn add_marriage_box(
        &mut self,
        level: [i64; 2],
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
    ) -> Result<usize, SubstError> {
        let text = self.calc.calc_lines(
            indi_handle,
            fams_handle,
            self.working_lines("CG2-fam-box", level, false),
        )?;
        self.boxes.push(DescendBox {
            boxstr: "CG2-fam-box",
            level,
            text,
            mark: None,
            line_to: None,
            handle: None,
        });
        Ok(self.boxes.len() - 1)
    }

    fn seen(&self, handle: Option<&str>) -> bool {
        handle.is_some_and(|h| self.families_seen.contains(h))
    }

    fn recurse(
        &mut self,
        person_handle: Option<&str>,
        x_level: i64,
        s_level: i64,
        father: Option<usize>,
    ) -> Result<(), SubstError> {
        let Some(person_handle) = person_handle else {
            return Ok(());
        };
        if x_level > self.max_generations {
            return Ok(());
        }
        if s_level > 0 && s_level == self.max_spouses {
            return Ok(());
        }
        if self.families_seen.contains(person_handle) {
            return Ok(());
        }
        let mut myself = None;
        let person = self.database.get_person_from_handle(person_handle)?;
        let family_handles = person.family_list.clone();
        if s_level == 0 {
            let val = family_handles.first().map(String::as_str);
            myself =
                Some(self.add_person_box([x_level, s_level], Some(person_handle), val, father)?);
        }
        // As in Gramps, the marriage and spouse boxes carry over from one family to the next.
        let mut marr = None;
        let mut spouse = None;
        let tmp_bold = self.bold_now;
        if s_level == 1 {
            self.bold_now = 0;
        }
        for family_handle in &family_handles {
            if self.families_seen.contains(family_handle) {
                continue;
            }
            self.families_seen.insert(family_handle.clone());
            let family = self.database.get_family_from_handle(family_handle)?;
            if self.inlc_marr && self.max_spouses > 0 {
                marr = Some(self.add_marriage_box(
                    [x_level, s_level + 1],
                    Some(person_handle),
                    Some(family_handle),
                )?);
            }
            let spouse_handle = find_spouse(&person, Some(&family));
            if self.max_spouses > s_level && !self.seen(spouse_handle.as_deref()) {
                let who = if s_level > 0 {
                    father
                } else if self.inlc_marr {
                    marr
                } else {
                    myself
                };
                spouse = Some(self.add_person_box(
                    [x_level, s_level + 1],
                    spouse_handle.as_deref(),
                    Some(family_handle),
                    who,
                )?);
            }
            for child_ref in &family.child_ref_list {
                let who = if self.inlc_marr && self.max_spouses > 0 {
                    marr
                } else if spouse.is_some() {
                    spouse
                } else {
                    myself
                };
                self.recurse(child_ref.r#ref.as_deref(), x_level + 1, 0, who)?;
            }
            if self.max_spouses > s_level && !self.seen(spouse_handle.as_deref()) {
                self.recurse(spouse_handle.as_deref(), x_level, s_level + 1, spouse)?;
            }
        }
        if s_level == 1 {
            self.bold_now = tmp_bold;
        }
        Ok(())
    }

    /// `add_family`: a family's father, marriage and mother in one column, and their children. Returns the boxes `[father, (marriage,) mother]`.
    fn add_family(
        &mut self,
        level: i64,
        family: &saga_model::family::Family,
        father2: Option<usize>,
    ) -> Result<Vec<usize>, SubstError> {
        let family_h = family.handle.clone().unwrap_or_default();
        let father_h = family.father_handle.as_deref();
        let mother_h = family.mother_handle.as_deref();
        self.bold_now = 2;
        let father_b = match father_h {
            Some(h) => self.add_person_box([level, 0], Some(h), Some(&family_h), father2)?,
            None => self.add_person_box([level, 0], None, None, father2)?,
        };
        let mut retrn = vec![father_b];
        let mut family_b = None;
        if self.inlc_marr {
            let b = self.add_marriage_box([level, 1], father_h, Some(&family_h))?;
            family_b = Some(b);
            retrn.push(b);
        }
        self.families_seen.insert(family_h.clone());
        let mother_b = match mother_h {
            Some(h) => self.add_person_box([level, 0], Some(h), Some(&family_h), Some(father_b))?,
            None => self.add_person_box([level, 0], None, None, Some(father_b))?,
        };
        retrn.push(mother_b);
        let family_line = family_b.unwrap_or(father_b);
        for child_ref in &family.child_ref_list {
            self.recurse(child_ref.r#ref.as_deref(), level + 1, 0, Some(family_line))?;
        }
        self.bold_now = 0;
        let line = match self.boxes[family_line].line_to {
            Some(line) => line,
            None => {
                self.lines.push(DescendLine {
                    start: vec![family_line],
                    end: Vec::new(),
                });
                self.boxes[family_line].line_to = Some(self.lines.len() - 1);
                self.lines.len() - 1
            }
        };
        if self.inlc_marr {
            self.lines[line].start.push(father_b);
        }
        self.lines[line].start.push(mother_b);
        Ok(retrn)
    }

    fn has_children(&self, person_handle: Option<&str>) -> Result<bool, SubstError> {
        let Some(person_handle) = person_handle else {
            return Ok(false);
        };
        if self.families_seen.contains(person_handle) {
            return Ok(false);
        }
        let person = self.database.get_person_from_handle(person_handle)?;
        for family_handle in &person.family_list {
            if !self.families_seen.contains(family_handle) {
                let family = self.database.get_family_from_handle(family_handle)?;
                if !family.child_ref_list.is_empty() {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn recurse_if(&mut self, person_handle: &str, level: i64) -> Result<(), SubstError> {
        let person = self.database.get_person_from_handle(person_handle)?;
        let mut show = false;
        if person.family_list.len() > 1 {
            show = true;
            if !self.inlc_marr {
                show = self.has_children(Some(person_handle))?;
            }
        }
        if show {
            self.bold_now = 1;
            self.recurse(Some(person_handle), level, 0, None)?;
        }
        Ok(())
    }

    /// `MakePersonTree.start`.
    fn start_person(&mut self, person_id: &str) -> Result<(), ReportError> {
        let center1 = self
            .database
            .get_person_from_gramps_id(person_id)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", person_id, 1),
                    "",
                )
            })?;
        let center1_h = center1.handle.clone().unwrap_or_default();
        let mut family2 = None;
        let mut family2_h = None;
        if self.do_parents {
            family2_h = center1.get_main_parents_family_handle().cloned();
            if let Some(h) = &family2_h {
                family2 = Some(
                    self.database
                        .get_family_from_handle(h)
                        .map_err(report_error)?,
                );
            }
        }
        let (father2_h, mother2_h) = match &family2 {
            Some(f) => (f.father_handle.clone(), f.mother_handle.clone()),
            None => (None, None),
        };
        if let Some(h) = family2_h {
            self.families_seen.insert(h);
        }
        if let Some(h) = &father2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        if let Some(family2) = &family2 {
            self.add_family(0, family2, None).map_err(report_error)?;
        } else {
            self.bold_now = 2;
            self.recurse(Some(&center1_h), 0, 0, None)
                .map_err(report_error)?;
        }
        self.bold_now = 0;
        if let Some(h) = &mother2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        Ok(())
    }

    /// The family of a person's main parents, when "Start with the parent(s)" is set.
    fn parents_family(
        &self,
        person: Option<&Person>,
    ) -> Result<(Option<String>, Option<saga_model::family::Family>), ReportError> {
        let Some(person) = person else {
            return Ok((None, None));
        };
        if !self.do_parents {
            return Ok((None, None));
        }
        let Some(h) = person.get_main_parents_family_handle().cloned() else {
            return Ok((None, None));
        };
        let family = self
            .database
            .get_family_from_handle(&h)
            .map_err(report_error)?;
        Ok((Some(h), Some(family)))
    }

    /// `MakeFamilyTree.start`.
    fn start_family(&mut self, family_id: &str) -> Result<(), ReportError> {
        let family1 = self
            .database
            .get_family_from_gramps_id(family_id)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Family %s is not in the Database").replacen("%s", family_id, 1),
                    "",
                )
            })?;
        let family1_h = family1.handle.clone().unwrap_or_default();
        let father1_h = family1.father_handle.clone();
        let father1 = match &father1_h {
            Some(h) => Some(
                self.database
                    .get_person_from_handle(h)
                    .map_err(report_error)?,
            ),
            None => None,
        };
        let (family2_h, family2) = self.parents_family(father1.as_ref())?;
        let (father2_h, mother2_h) = match &family2 {
            Some(f) => (f.father_handle.clone(), f.mother_handle.clone()),
            None => (None, None),
        };
        if let Some(h) = family2_h {
            self.families_seen.insert(h);
        }
        if let Some(h) = &mother2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        if let Some(h) = &father2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        self.families_seen.insert(family1_h.clone());
        if self.max_spouses == 0
            && !self
                .has_children(father1_h.as_deref())
                .map_err(report_error)?
        {
            // `families_seen.add(None)` when there is no father: no handle matches it.
            if let Some(h) = &father1_h {
                self.families_seen.insert(h.clone());
            }
        }
        let mut family2_l = None;
        if let Some(family2) = &family2 {
            let father1 = father1.as_ref().expect("the father's parents were found");
            let mut show = false;
            if father1.family_list.len() > 1 {
                show = true;
                if !self.inlc_marr && self.max_spouses == 0 {
                    show = self
                        .has_children(father1_h.as_deref())
                        .map_err(report_error)?;
                }
            }
            if !show && let Some(h) = &father1_h {
                self.families_seen.insert(h.clone());
            }
            family2_l = Some(self.add_family(0, family2, None).map_err(report_error)?);
        } else if let Some(h) = &father1_h {
            self.recurse_if(h, 1).map_err(report_error)?;
        }
        let pick = |l: &Vec<usize>, inlc_marr: bool| if inlc_marr { l[1] } else { l[0] };
        let family2_line = family2_l.as_ref().map(|l| pick(l, self.inlc_marr));
        let family1_l = self
            .add_family(1, &family1, family2_line)
            .map_err(report_error)?;
        let mother1_b = *family1_l.last().expect("add_family returns the mother");
        // A family without children: Gramps hangs a placeholder box from it, which `MakeReport` takes off the line again; Saga makes none.

        let mother1_h = family1.mother_handle.clone();
        let mother1 = match &mother1_h {
            Some(h) => Some(
                self.database
                    .get_person_from_handle(h)
                    .map_err(report_error)?,
            ),
            None => None,
        };
        let (_, family2) = self.parents_family(mother1.as_ref())?;
        let (father2_h, mother2_h) = match &family2 {
            Some(f) => (f.father_handle.clone(), f.mother_handle.clone()),
            None => (None, None),
        };
        self.families_seen = HashSet::from([family1_h]);
        if self.max_spouses == 0
            && !self
                .has_children(mother1_h.as_deref())
                .map_err(report_error)?
            && let Some(h) = &mother1_h
        {
            self.families_seen.insert(h.clone());
        }
        if let (Some(h), Some(mother1)) = (&mother1_h, &mother1)
            && mother1.family_list.len() < 2
        {
            self.families_seen.insert(h.clone());
        }
        if family2.is_none()
            && mother1.is_some()
            && let Some(h) = &mother1_h
        {
            self.recurse_if(h, 1).map_err(report_error)?;
        }
        if let Some(family2) = &family2 {
            let family2_l = self.add_family(0, family2, None).map_err(report_error)?;
            let family2_box = pick(&family2_l, self.inlc_marr);
            let line = self.boxes[family2_box]
                .line_to
                .expect("add_family gives the family a line");
            self.lines[line].end.insert(0, mother1_b);
        }
        if let Some(h) = &mother2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        if let Some(h) = &father2_h {
            self.recurse_if(h, 0).map_err(report_error)?;
        }
        Ok(())
    }
}

/// `_get_names`.
fn names(locale: &ReportLocale, persons: &[Person]) -> Result<Vec<String>, ReportError> {
    persons
        .iter()
        .map(|p| locale.name_display.display(p).map_err(report_error))
        .collect()
}

/// Python's `%` with named fields.
fn named(template: &str, fields: &[(&str, &str)]) -> String {
    let mut text = template.to_owned();
    for (key, value) in fields {
        text = text.replace(&format!("%({key})s"), value);
    }
    text
}

/// `DescendantTitleBase.descendant_print`.
fn descendant_print(
    locale: &ReportLocale,
    person_list: &[Person],
    person_list2: &[Person],
) -> Result<String, ReportError> {
    let (mut list1, mut list2) = (person_list.to_vec(), person_list2.to_vec());
    if list1.len() == 1 && list2.len() == 1 {
        list1.append(&mut list2);
    }
    let names1 = names(locale, &list1)?;
    let get = |names: &[String], i: usize| names.get(i).cloned().unwrap_or_default();
    let title = if !list2.is_empty() {
        let names2 = names(locale, &list2)?;
        if names1.len() + names2.len() == 3 {
            if names1.len() == 1 {
                named(
                    &locale.tr("Descendant Chart for %(person)s and %(father1)s, %(mother1)s"),
                    &[
                        ("person", &get(&names1, 0)),
                        ("father1", &get(&names2, 0)),
                        ("mother1", &get(&names2, 1)),
                    ],
                )
            } else {
                named(
                    &locale.tr("Descendant Chart for %(person)s, %(father1)s and %(mother1)s"),
                    &[
                        ("father1", &get(&names1, 0)),
                        ("mother1", &get(&names1, 1)),
                        ("person", &get(&names2, 0)),
                    ],
                )
            }
        } else {
            named(
                &locale.tr(
                    "Descendant Chart for %(father1)s, %(father2)s and %(mother1)s, %(mother2)s",
                ),
                &[
                    ("father1", &get(&names1, 0)),
                    ("mother1", &get(&names1, 1)),
                    ("father2", &get(&names2, 0)),
                    ("mother2", &get(&names2, 1)),
                ],
            )
        }
    } else if names1.len() == 1 {
        named(
            &locale.tr("Descendant Chart for %(person)s"),
            &[("person", &get(&names1, 0))],
        )
    } else {
        named(
            &locale.tr("Descendant Chart for %(father)s and %(mother)s"),
            &[("father", &get(&names1, 0)), ("mother", &get(&names1, 1))],
        )
    };
    Ok(title)
}

/// The persons of the given handles that exist.
fn persons_of(
    database: &dyn ReadDb,
    handles: &[Option<String>],
) -> Result<Vec<Person>, ReportError> {
    handles
        .iter()
        .flatten()
        .map(|h| database.get_person_from_handle(h).map_err(report_error))
        .collect()
}

/// `DescendantTitleBase.get_parents`.
fn get_parents(database: &dyn ReadDb, family_id: &str) -> Result<Vec<Person>, ReportError> {
    let family = database
        .get_family_from_gramps_id(family_id)
        .map_err(report_error)?
        .ok_or_else(|| {
            ReportError::new(&format!("Family {family_id} is not in the Database"), "")
        })?;
    persons_of(
        database,
        &[family.father_handle.clone(), family.mother_handle.clone()],
    )
}

/// The parents in a person's main family, if any.
fn main_parents(database: &dyn ReadDb, person: &Person) -> Result<Vec<Person>, ReportError> {
    let Some(h) = person.get_main_parents_family_handle() else {
        return Ok(Vec::new());
    };
    let family = database.get_family_from_handle(h).map_err(report_error)?;
    persons_of(
        database,
        &[family.father_handle.clone(), family.mother_handle.clone()],
    )
}

/// `GuiConnect.Title_class(...).calc_title(center_id)`.
fn calc_title(
    database: &dyn ReadDb,
    locale: &ReportLocale,
    person_chart: bool,
    title_type: i64,
    show_parents: bool,
    center_id: &str,
) -> Result<Title, ReportError> {
    let titled = |class: &'static str, text: String| Title {
        class,
        text,
        mark_text: None,
    };
    let center = || -> Result<Person, ReportError> {
        database
            .get_person_from_gramps_id(center_id)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(&format!("Person {center_id} is not in the Database"), "")
            })
    };
    Ok(match title_type {
        0 => Title {
            class: "TitleNone",
            text: String::new(),
            mark_text: Some(locale.tr("Descendant Graph")),
        },
        1 if person_chart && show_parents => {
            let center = center()?;
            let mut person_list = main_parents(database, &center)?;
            if person_list.is_empty() {
                person_list = vec![center];
            }
            titled("TitleDPY", descendant_print(locale, &person_list, &[])?)
        }
        1 if person_chart => titled("TitleDPN", descendant_print(locale, &[center()?], &[])?),
        1 if show_parents => {
            let my_parents = get_parents(database, center_id)?;
            let parent_list = |person: &Person| -> Result<Vec<Person>, ReportError> {
                let parents = main_parents(database, person)?;
                Ok(if parents.is_empty() {
                    vec![person.clone()]
                } else {
                    parents
                })
            };
            let dad_parents = match my_parents.first() {
                Some(p) => parent_list(p)?,
                None => Vec::new(),
            };
            let mom_parents = match my_parents.get(1) {
                Some(p) => parent_list(p)?,
                None => Vec::new(),
            };
            titled(
                "TitleDFY",
                descendant_print(locale, &dad_parents, &mom_parents)?,
            )
        }
        1 => titled(
            "TitleDFN",
            descendant_print(locale, &get_parents(database, center_id)?, &[])?,
        ),
        2 => {
            let parents = get_parents(database, center_id)?;
            let names = names(locale, &parents)?;
            let text = match names.as_slice() {
                [person] => named(
                    &locale.tr("Family Chart for %(person)s"),
                    &[("person", person)],
                ),
                [father1, mother1] => named(
                    &locale.tr("Family Chart for %(father1)s and %(mother1)s"),
                    &[("father1", father1), ("mother1", mother1)],
                ),
                _ => String::new(),
            };
            titled("TitleF", text)
        }
        _ => {
            let family = database
                .get_family_from_gramps_id(center_id)
                .map_err(report_error)?
                .ok_or_else(|| {
                    ReportError::new(&format!("Family {center_id} is not in the Database"), "")
                })?;
            let kids = persons_of(
                database,
                &family
                    .child_ref_list
                    .iter()
                    .map(|c| c.r#ref.clone())
                    .collect::<Vec<_>>(),
            )?;
            let cousin_names = names(locale, &kids)?.join(&locale.tr(", "));
            titled(
                "TitleC",
                named(
                    &locale.tr("Cousin Chart for %(names)s"),
                    &[("names", &cousin_names)],
                ),
            )
        }
    })
}

/// `DescendTree.begin_report`, up to the canvas: the walk, the title and the note. `report` is the report's id (`descend_chart` or `family_descend_chart`), `database` the report's database (behind the privacy and living proxies of the options), `locale` the report's locale.
pub fn make_canvas(
    report: &str,
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
) -> Result<Canvas, ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let person_chart = is_person_chart(report);
    let center_id = value_of(menu, "pid").py_str();
    let repl = lines_value(menu, "replace_list");
    let max_spouses = get_int("maxspouse");
    let mut tree = RecurseDown {
        database,
        calc: CalcLines::new(database, &repl, locale, &locale.name_display),
        formats: Formats {
            descend: lines_value(menu, "descend_disp"),
            spouse: lines_value(menu, "spouse_disp"),
            marr: vec![value_of(menu, "marr_disp").py_str()],
        },
        boxes: Vec::new(),
        lines: Vec::new(),
        families_seen: HashSet::new(),
        do_parents: value_of(menu, "show_parents").truth(),
        max_generations: get_int("maxgen") - i64::from(person_chart),
        max_spouses,
        inlc_marr: value_of(menu, "inc_marr").truth() && max_spouses != 0,
        bold_direct: value_of(menu, "bolddirect").truth(),
        bold_now: 0,
    };
    if person_chart {
        tree.start_person(&center_id)?;
    } else {
        tree.start_family(&center_id)?;
    }
    let title = calc_title(
        database,
        locale,
        person_chart,
        get_int("report_title"),
        value_of(menu, "show_parents").truth(),
        &center_id,
    )?;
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

    // `MakeReport.start`: with nothing in the first column, every box moves one column left.
    let mut boxes = tree.boxes;
    if !boxes.iter().any(|b| b.level[0] == 0) {
        for b in &mut boxes {
            b.level[0] -= 1;
        }
    }
    // The lines in the order of the boxes that draw them.
    let mut order = vec![None; tree.lines.len()];
    let mut lines = Vec::new();
    for b in &mut boxes {
        if let Some(line) = b.line_to {
            let index = *order[line].get_or_insert_with(|| {
                lines.push(tree.lines[line].clone());
                lines.len() - 1
            });
            b.line_to = Some(index);
        }
    }
    Ok(Canvas {
        boxes,
        lines,
        title,
        note,
    })
}

/// The canvas as a Saga tree chart: generations as columns, each descendant with their marriages and spouses as one block, the children of a family hanging from it, the title and the note. Gramps' "Compress tree" chooses between the tidy layout and one row per box.
pub fn chart(
    canvas: &Canvas,
    database: &dyn ReadDb,
    menu: &Menu,
    direction: Direction,
) -> TreeChart {
    let n = canvas.boxes.len();
    // A block: a box of spouse level 0 and the boxes after it in its column, up to the next box of spouse level 0; the members of a family `add_family` made join its first box.
    let mut attach: Vec<Option<usize>> = vec![None; n];
    let mut last_in_column: std::collections::HashMap<i64, usize> = Default::default();
    for (i, b) in canvas.boxes.iter().enumerate() {
        if b.level[1] > 0 {
            attach[i] = last_in_column.get(&b.level[0]).copied();
        }
        last_in_column.insert(b.level[0], i);
    }
    // The father of a family `add_family` made heads the block; its mother joins the block after the marriage.
    for line in &canvas.lines {
        let Some((first, rest)) = line.start.split_first() else {
            continue;
        };
        let head = attach[*first].map_or(*first, |a| {
            if canvas.boxes[*first].level[1] > 0 {
                a
            } else {
                *first
            }
        });
        for member in rest {
            if *member != head && canvas.boxes[*member].level[1] == 0 && attach[*member].is_none() {
                attach[*member] = Some(*first);
            }
        }
    }
    let mut parent: Vec<Option<usize>> = vec![None; n];
    for line in &canvas.lines {
        for end in &line.end {
            if parent[*end].is_none() {
                parent[*end] = line.start.first().copied();
            }
        }
    }
    // The block takes the first parent of its members.
    let head = |mut i: usize| {
        for _ in 0..n {
            match attach[i] {
                Some(a) if a != i => i = a,
                _ => break,
            }
        }
        i
    };
    for i in 0..n {
        let h = head(i);
        if parent[h].is_none() && parent[i].is_some() && h != i {
            parent[h] = parent[i];
        }
    }
    let boxes = canvas
        .boxes
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let kind = match b.boxstr {
                "CG2-fam-box" => BoxKind::Family,
                _ => BoxKind::Person(accent(database, b.handle.as_deref())),
            };
            ChartBox {
                id: format!("B{i}"),
                column: b.level[0].max(0) as usize,
                parent: if head(i) == i { parent[i] } else { None },
                attach: attach[i],
                mirrored: false,
                kind,
                lines: b.text.clone(),
                label: None,
                slot: i as f32,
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
    let _ = menu;
    TreeChart {
        boxes,
        links,
        title: (!canvas.title.text.is_empty()).then(|| canvas.title.text.clone()),
        note,
        layout: Layout::Tidy,
        direction,
    }
}

/// `DescendTree(database, options, user)` then `begin_report`, and the chart Saga draws: the report's locale (`trans`), its date and name formats, its database behind the privacy and living proxies, the canvas and the chart. `report` is the report's id, `name_formats` the tree's own name formats, `image_of` reads a media file for the portraits. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    report: &str,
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
        let canvas = make_canvas(report, db, menu, locale)?;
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
