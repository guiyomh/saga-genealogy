//! Port of gramps/plugins/drawreport/drawplugins.gpr.py, gramps/plugins/graph/graphplugins.gpr.py and gramps/plugins/textreport/textplugins.gpr.py: the registrations of the drawn reports, the graphs and the text reports, so the command line takes Gramps' report names.
//!
//! Gramps' plugin manager loads a report from its registration (`fname`, `reportclass`, `optionclass`); Saga's reports are compiled in, and [`PluginData::implemented`] says which of them Saga can make yet (`port/plans/etape-8.md`).

use crate::report::constants::{CATEGORY_DRAW, CATEGORY_GRAPHVIZ, CATEGORY_TEXT};
use crate::tr;

/// `REPORT_MODE_GUI`, `REPORT_MODE_BKI`, `REPORT_MODE_CLI` of gramps/gen/plug/_pluginreg.py.
pub const REPORT_MODE_GUI: u8 = 1;
pub const REPORT_MODE_BKI: u8 = 2;
pub const REPORT_MODE_CLI: u8 = 4;

/// What a report's registration says, for Saga.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluginData {
    pub id: &'static str,
    /// The name, untranslated (`_()` marks it).
    name: &'static str,
    description: &'static str,
    pub fname: &'static str,
    pub category: i64,
    pub reportclass: &'static str,
    pub optionclass: &'static str,
    /// The modes, `REPORT_MODE_*` or-ed together.
    pub report_modes: u8,
    pub require_active: bool,
}

impl PluginData {
    /// The name in the language of the interface.
    pub fn name(&self) -> String {
        tr(self.name)
    }

    /// The description in the language of the interface.
    pub fn description(&self) -> String {
        tr(self.description)
    }

    /// Whether Saga makes this report yet.
    pub fn implemented(&self) -> bool {
        matches!(
            self.id,
            "ancestor_chart"
                | "ancestor_chart,BKI"
                | "descend_chart"
                | "descend_chart,BKI"
                | "family_descend_chart"
                | "family_descend_chart,BKI"
                | "fan_chart"
                | "fan_chart,BKI"
                | "hourglass_graph"
                | "familylines_graph"
                | "rel_graph"
                | "timeline"
                | "statistics_chart"
                | "calendar"
                | "ancestor_report"
                | "descend_report"
                | "det_ancestor_report"
                | "det_descendant_report"
                | "endofline_report"
                | "family_group"
                | "indiv_complete"
                | "kinship_report"
                | "notelinkreport"
                | "number_of_ancestors"
                | "place_report"
                | "records"
                | "summary"
                | "simple_book_title"
                | "custom_text"
                | "table_of_contents"
                | "alphabetical_index"
                | "tag_report"
                | "birthday_report"
        )
    }
}

const GUI_CLI: u8 = REPORT_MODE_GUI | REPORT_MODE_CLI;
const ALL: u8 = REPORT_MODE_GUI | REPORT_MODE_BKI | REPORT_MODE_CLI;

const fn draw(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    fname: &'static str,
    classes: (&'static str, &'static str),
    report_modes: u8,
    require_active: bool,
) -> PluginData {
    PluginData {
        id,
        name,
        description,
        fname,
        category: CATEGORY_DRAW,
        reportclass: classes.0,
        optionclass: classes.1,
        report_modes,
        require_active,
    }
}

const fn text(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    fname: &'static str,
    classes: (&'static str, &'static str),
    report_modes: u8,
    require_active: bool,
) -> PluginData {
    PluginData {
        id,
        name,
        description,
        fname,
        category: CATEGORY_TEXT,
        reportclass: classes.0,
        optionclass: classes.1,
        report_modes,
        require_active,
    }
}

const fn graph(
    id: &'static str,
    name: &'static str,
    description: &'static str,
    fname: &'static str,
    classes: (&'static str, &'static str),
    require_active: bool,
) -> PluginData {
    PluginData {
        id,
        name,
        description,
        fname,
        category: CATEGORY_GRAPHVIZ,
        reportclass: classes.0,
        optionclass: classes.1,
        report_modes: GUI_CLI,
        require_active,
    }
}

/// The registrations, in the order of the three files. `require_active` is Gramps' default (`True`) unless a registration sets it.
pub const PLUGINS: &[PluginData] = &[
    draw(
        "ancestor_chart,BKI",
        "Ancestor Chart",
        "Produces a graphical ancestral chart",
        "ancestortree.py",
        ("AncestorTree", "AncestorTreeOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    draw(
        "ancestor_chart",
        "Ancestor Tree",
        "Produces a graphical ancestral tree",
        "ancestortree.py",
        ("AncestorTree", "AncestorTreeOptions"),
        GUI_CLI,
        true,
    ),
    draw(
        "calendar",
        "Calendar",
        "Produces a graphical calendar",
        "calendarreport.py",
        ("Calendar", "CalendarOptions"),
        ALL,
        true,
    ),
    draw(
        "descend_chart,BKI",
        "Descendant Chart",
        "Produces a graphical descendant chart",
        "descendtree.py",
        ("DescendTree", "DescendTreeOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    draw(
        "descend_chart",
        "Descendant Tree",
        "Produces a graphical descendant tree",
        "descendtree.py",
        ("DescendTree", "DescendTreeOptions"),
        GUI_CLI,
        true,
    ),
    draw(
        "family_descend_chart,BKI",
        "Family Descendant Chart",
        "Produces a graphical descendant chart around a family",
        "descendtree.py",
        ("DescendTree", "DescendTreeOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    draw(
        "family_descend_chart",
        "Family Descendant Tree",
        "Produces a graphical descendant tree around a family",
        "descendtree.py",
        ("DescendTree", "DescendTreeOptions"),
        GUI_CLI,
        true,
    ),
    draw(
        "fan_chart",
        "Fan Chart",
        "Produces fan charts",
        "fanchart.py",
        ("FanChart", "FanChartOptions"),
        ALL,
        true,
    ),
    draw(
        "statistics_chart",
        "Statistics Charts",
        "Produces statistical bar and pie charts of the people in the database",
        "statisticschart.py",
        ("StatisticsChart", "StatisticsChartOptions"),
        ALL,
        false,
    ),
    draw(
        "timeline",
        "Timeline Chart",
        "Produces a timeline chart.",
        "timeline.py",
        ("TimeLine", "TimeLineOptions"),
        ALL,
        true,
    ),
    graph(
        "familylines_graph",
        "Family Lines Graph",
        "Produces family line graphs using Graphviz.",
        "gvfamilylines.py",
        ("FamilyLinesReport", "FamilyLinesOptions"),
        false,
    ),
    graph(
        "hourglass_graph",
        "Hourglass Graph",
        "Produces an hourglass graph using Graphviz.",
        "gvhourglass.py",
        ("HourGlassReport", "HourGlassOptions"),
        true,
    ),
    graph(
        "rel_graph",
        "Relationship Graph",
        "Produces relationship graphs using Graphviz.",
        "gvrelgraph.py",
        ("RelGraphReport", "RelGraphOptions"),
        true,
    ),
    text(
        "ancestor_report",
        "Ahnentafel Report",
        "Produces a textual ancestral report",
        "ancestorreport.py",
        ("AncestorReport", "AncestorOptions"),
        ALL,
        true,
    ),
    text(
        "birthday_report",
        "Birthday and Anniversary Report",
        "Produces a report of birthdays and anniversaries",
        "birthdayreport.py",
        ("BirthdayReport", "BirthdayOptions"),
        ALL,
        true,
    ),
    text(
        "custom_text",
        "Custom Text",
        "Add custom text to the book report",
        "custombooktext.py",
        ("CustomText", "CustomTextOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    text(
        "descend_report",
        "Descendant Report",
        "Produces a list of descendants of the active person",
        "descendreport.py",
        ("DescendantReport", "DescendantOptions"),
        ALL,
        true,
    ),
    text(
        "det_ancestor_report",
        "Detailed Ancestral Report",
        "Produces a detailed ancestral report",
        "detancestralreport.py",
        ("DetAncestorReport", "DetAncestorOptions"),
        ALL,
        true,
    ),
    text(
        "det_descendant_report",
        "Detailed Descendant Report",
        "Produces a detailed descendant report",
        "detdescendantreport.py",
        ("DetDescendantReport", "DetDescendantOptions"),
        ALL,
        true,
    ),
    text(
        "endofline_report",
        "End of Line Report",
        "Produces a textual end of line report",
        "endoflinereport.py",
        ("EndOfLineReport", "EndOfLineOptions"),
        ALL,
        true,
    ),
    text(
        "family_group",
        "Family Group Report",
        "Produces a family group report showing information on a set of parents and their children.",
        "familygroup.py",
        ("FamilyGroup", "FamilyGroupOptions"),
        ALL,
        true,
    ),
    text(
        "indiv_complete",
        "Complete Individual Report",
        "Produces a complete report on the selected people",
        "indivcomplete.py",
        ("IndivCompleteReport", "IndivCompleteOptions"),
        ALL,
        true,
    ),
    text(
        "kinship_report",
        "Kinship Report",
        "Produces a textual report of kinship for a given person",
        "kinshipreport.py",
        ("KinshipReport", "KinshipOptions"),
        ALL,
        true,
    ),
    text(
        "tag_report",
        "Tag Report",
        "Produces a list of people with a specified tag",
        "tagreport.py",
        ("TagReport", "TagOptions"),
        ALL,
        false,
    ),
    text(
        "number_of_ancestors",
        "Number of Ancestors Report",
        "Counts number of ancestors of selected person",
        "numberofancestorsreport.py",
        ("NumberOfAncestorsReport", "NumberOfAncestorsOptions"),
        ALL,
        true,
    ),
    text(
        "place_report",
        "Place Report",
        "Produces a textual place report",
        "placereport.py",
        ("PlaceReport", "PlaceOptions"),
        ALL,
        false,
    ),
    text(
        "simple_book_title",
        "Title Page",
        "Produces a title page for book reports.",
        "simplebooktitle.py",
        ("SimpleBookTitle", "SimpleBookTitleOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    text(
        "summary",
        "Database Summary Report",
        "Provides a summary of the current database",
        "summary.py",
        ("SummaryReport", "SummaryOptions"),
        ALL,
        false,
    ),
    text(
        "table_of_contents",
        "Table Of Contents",
        "Produces a table of contents for book reports.",
        "tableofcontents.py",
        ("TableOfContents", "TableOfContentsOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    text(
        "alphabetical_index",
        "Alphabetical Index",
        "Produces an alphabetical index for book reports.",
        "alphabeticalindex.py",
        ("AlphabeticalIndex", "AlphabeticalIndexOptions"),
        REPORT_MODE_BKI,
        true,
    ),
    text(
        "records",
        "Records Report",
        "Shows some interesting records about people and families",
        "recordsreport.py",
        ("RecordsReport", "RecordsReportOptions"),
        ALL,
        true,
    ),
    text(
        "notelinkreport",
        "Note Link Report",
        "Shows status of links in notes",
        "notelinkreport.py",
        ("NoteLinkReport", "NoteLinkOptions"),
        ALL,
        true,
    ),
];

/// `get_reg_bookitems`: the reports registered as book items.
pub fn get_reg_bookitems() -> Vec<&'static PluginData> {
    PLUGINS
        .iter()
        .filter(|p| p.report_modes & REPORT_MODE_BKI != 0)
        .collect()
}

/// `get_reg_reports(gui)`: the reports of the command line (`gui=False`) or of the interface.
pub fn get_reg_reports(gui: bool) -> Vec<&'static PluginData> {
    let mode = if gui {
        REPORT_MODE_GUI
    } else {
        REPORT_MODE_CLI
    };
    PLUGINS
        .iter()
        .filter(|p| p.report_modes & mode != 0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_reports() {
        let ids: Vec<&str> = get_reg_reports(false).iter().map(|p| p.id).collect();
        assert_eq!(
            ids,
            [
                "ancestor_chart",
                "calendar",
                "descend_chart",
                "family_descend_chart",
                "fan_chart",
                "statistics_chart",
                "timeline",
                "familylines_graph",
                "hourglass_graph",
                "rel_graph",
                "ancestor_report",
                "birthday_report",
                "descend_report",
                "det_ancestor_report",
                "det_descendant_report",
                "endofline_report",
                "family_group",
                "indiv_complete",
                "kinship_report",
                "tag_report",
                "number_of_ancestors",
                "place_report",
                "summary",
                "records",
                "notelinkreport"
            ]
        );
    }
}
