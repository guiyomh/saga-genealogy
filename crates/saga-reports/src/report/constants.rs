//! Port of gramps/gen/plug/report/_constants.py, with the report categories of gramps/gen/plug/_pluginreg.py.

use crate::tr;

pub const CATEGORY_TEXT: i64 = 0;
pub const CATEGORY_DRAW: i64 = 1;
pub const CATEGORY_CODE: i64 = 2;
pub const CATEGORY_WEB: i64 = 3;
pub const CATEGORY_BOOK: i64 = 4;
pub const CATEGORY_GRAPHVIZ: i64 = 5;
pub const CATEGORY_TREE: i64 = 6;

/// `standalone_categories`: the identifier and translated name of each category.
pub fn standalone_categories() -> Vec<(i64, &'static str, String)> {
    vec![
        (CATEGORY_TEXT, "RepText", tr("Text Reports")),
        (CATEGORY_DRAW, "RepGraph", tr("Graphical Reports")),
        (CATEGORY_CODE, "RepCode", tr("Code Generators")),
        (CATEGORY_WEB, "RepWeb", tr("Web Pages")),
        (CATEGORY_BOOK, "RepBook", tr("Books")),
        (CATEGORY_GRAPHVIZ, "Graphs", tr("Graphs")),
        (CATEGORY_TREE, "Trees", tr("Trees")),
    ]
}

/// `book_categories`.
pub fn book_categories() -> Vec<(i64, String)> {
    vec![(CATEGORY_TEXT, tr("Text")), (CATEGORY_DRAW, tr("Graphics"))]
}
