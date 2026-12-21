//! Port of gramps/gui/widgets/reorderfam.py: reordering the families a person is a parent in and the families they are a child of. The dialog's lists, its up and down moves with their guards, and the result its OK button commits; the commit itself, an edit, comes with batch 4's undo and redo (`port/plans/etape-7.md`).
//!
//! Also the reordering of a family's children by drag (`Family.set_child_ref_list`, as Gramps' `ChildEmbedList` drag and drop does in gramps/gui/editors/displaytabs/childembedlist.py), enabled with batch 4 too.

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::person::Person;

/// A row of the parent families list: father, mother and the family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentRow {
    pub father: String,
    pub mother: String,
    pub handle: Handle,
}

/// A row of the families list: spouse, relationship type and the family.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyRow {
    pub spouse: String,
    pub relationship: String,
    pub handle: Handle,
}

/// The Reorder Relationships dialog (`Reorder`).
#[derive(Debug, Clone, PartialEq)]
pub struct Reorder {
    pub person: Person,
    pub parent_list: Vec<Handle>,
    pub family_list: Vec<Handle>,
    pub parent_rows: Vec<ParentRow>,
    pub family_rows: Vec<FamilyRow>,
}

fn name_of(db: &dyn ReadDb, handle: Option<&Handle>) -> String {
    handle
        .filter(|h| !h.is_empty())
        .and_then(|h| db.get_person_from_handle(h).ok())
        .and_then(|p| display_name::displayer().display(&p).ok())
        .unwrap_or_default()
}

/// Move `list[row]` up one place: nothing for the first row or no selection, as `pup_clicked` and `fup_clicked`.
fn up<T>(list: &mut [T], row: Option<usize>) {
    if let Some(row) = row.filter(|r| *r > 0 && *r < list.len()) {
        list.swap(row - 1, row);
    }
}

/// Move `list[row]` down one place: nothing for the last row or no selection, as `pdown_clicked` and `fdown_clicked`.
fn down<T>(list: &mut [T], row: Option<usize>) {
    if let Some(row) = row.filter(|r| r + 1 < list.len()) {
        list.swap(row, row + 1);
    }
}

impl Reorder {
    /// `Reorder.__init__` and `fill_data`.
    pub fn new(db: &dyn ReadDb, handle: &str) -> Option<Self> {
        let person = db.get_person_from_handle(handle).ok()?;
        let parent_list = person.get_parent_family_handle_list().clone();
        let family_list = person.get_family_handle_list().clone();
        let parent_rows = parent_list
            .iter()
            .filter_map(|h| {
                let family = db.get_family_from_handle(h).ok()?;
                Some(ParentRow {
                    father: name_of(db, family.get_father_handle()),
                    mother: name_of(db, family.get_mother_handle()),
                    handle: h.clone(),
                })
            })
            .collect();
        let family_rows = family_list
            .iter()
            .filter_map(|h| {
                let family = db.get_family_from_handle(h).ok()?;
                let father = family.get_father_handle().filter(|f| !f.is_empty());
                let spouse = if father.is_some() && father != person.handle.as_ref() {
                    name_of(db, father)
                } else {
                    name_of(db, family.get_mother_handle())
                };
                Some(FamilyRow {
                    spouse,
                    relationship: family.get_relationship().to_string(),
                    handle: h.clone(),
                })
            })
            .collect();
        Some(Reorder {
            person,
            parent_list,
            family_list,
            parent_rows,
            family_rows,
        })
    }

    /// Whether the up and down buttons of each list are enabled: there are several rows (`penable`, `fenable`).
    pub fn enabled(&self) -> (bool, bool) {
        (self.parent_list.len() > 1, self.family_list.len() > 1)
    }

    pub fn pup(&mut self, row: Option<usize>) {
        up(&mut self.parent_rows, row);
        up(&mut self.parent_list, row);
    }

    pub fn pdown(&mut self, row: Option<usize>) {
        down(&mut self.parent_rows, row);
        down(&mut self.parent_list, row);
    }

    pub fn fup(&mut self, row: Option<usize>) {
        up(&mut self.family_rows, row);
        up(&mut self.family_list, row);
    }

    pub fn fdown(&mut self, row: Option<usize>) {
        down(&mut self.family_rows, row);
        down(&mut self.family_list, row);
    }

    /// The person as `ok_clicked` commits it: Gramps' lists are the person's own, so the reordering is already in them.
    pub fn result(&self) -> Person {
        let mut person = self.person.clone();
        person.set_parent_family_handle_list(self.parent_list.clone());
        person.set_family_handle_list(self.family_list.clone());
        person
    }
}

/// A family's children after a child is dragged from `from` to `to`: the list `Family.set_child_ref_list` receives.
pub fn move_child(children: &[ChildRef], from: usize, to: usize) -> Vec<ChildRef> {
    let mut list = children.to_vec();
    if from < list.len() {
        let child = list.remove(from);
        list.insert(to.min(list.len()), child);
    }
    list
}
