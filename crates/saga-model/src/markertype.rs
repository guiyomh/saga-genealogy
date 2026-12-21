//! Port of gramps/gen/lib/markertype.py

use crate::gramps_type;

gramps_type! {
    /// Gramps `MarkerType`: class for handling data markers.
    pub enum MarkerType: "MarkerType" {
        None = NONE = -1,
        Complete = COMPLETE = 1,
        TodoType = TODO_TYPE = 2,
    }
    custom: CUSTOM = 0;
    default: NONE;
    datamap: [
        (NONE, "", ""),
        (CUSTOM, "Custom", "Custom"),
        (COMPLETE, "Complete", "Complete"),
        (TODO_TYPE, "ToDo", "ToDo"),
    ];
}
