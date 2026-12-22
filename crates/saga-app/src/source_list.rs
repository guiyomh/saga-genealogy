//! The sources list (D14) with its Citations and Repositories tabs: port of gramps/gui/views/treemodels/sourcemodel.py, citationlistmodel.py, repomodel.py and gramps/plugins/view/sourceview.py, citationlistview.py, repoview.py.
//!
//! Batch 10 of `port/plans/etape-7-ecrans.md`: an empty module until that batch fills it.

use crate::list_view::ListModel;

/// The model of this list, `None` until it is built: the rail shows its entry disabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    None
}
