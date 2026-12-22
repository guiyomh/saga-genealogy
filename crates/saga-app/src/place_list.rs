//! The places list (D13), as a hierarchy or a list: port of gramps/gui/views/treemodels/placemodel.py and gramps/plugins/view/placetreeview.py, placelistview.py.
//!
//! Batch 10 of `port/plans/etape-7-ecrans.md`: an empty module until that batch fills it.

use crate::list_view::ListModel;

/// The model of this list, `None` until it is built: the rail shows its entry disabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    None
}
