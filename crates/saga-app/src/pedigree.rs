//! The ancestor tree of the D4 mockup, as data: the active person's ancestors over a number of generations, then their children.
//!
//! Ports `PedigreeView.find_tree` of gramps/plugins/view/pedigreeview.py: the ancestors in a list where the person at `i` has their father at `2i + 1` and their mother at `2i + 2`, through each person's first parent family, with whether each parent is a birth parent (Gramps draws the other lines dashed) and `probably_alive` for the box colours (`crate::graph_colors`). The children are those of `find_children` (gramps/gen/utils/db.py), as Gramps' pedigree view lists them beside the active person. The layout, the sourcing dots and the preview are Saga's (`port/notes.md`, M7).

use saga_calc::ReadDb;
use saga_calc::alive::probably_alive;
use saga_calc::utils_db::find_children;
use saga_model::childreftype::ChildRefType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;

use crate::graph_colors::{color_graph_box, hex};
use crate::sheet::{self, PersonCard, Sourcing};

/// The fewest and most generations the tree shows.
pub const MIN_GENERATIONS: usize = 2;
pub const MAX_GENERATIONS: usize = 8;

/// A person's box in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedigreeBox {
    pub card: PersonCard,
    pub alive: bool,
    /// Whether the line to the child is a birth relationship (`ChildRefType.BIRTH`); Gramps' `val`, false for the person.
    pub birth: bool,
    /// The box's fill and border colours (`color_graph_box`).
    pub fill: u32,
    pub border: u32,
    pub sourcing: Sourcing,
}

/// The ancestor tree of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedigree {
    pub generations: usize,
    /// `2^generations - 1` slots: the person at 0, the father of `i` at `2i + 1`, the mother at `2i + 2`.
    pub boxes: Vec<Option<PedigreeBox>>,
    /// The deepest generation that has someone (1 for the person alone).
    pub depth: usize,
    pub children: Vec<PersonCard>,
}

impl Pedigree {
    /// The tree of `handle` over `generations` generations (bounded by [`MIN_GENERATIONS`] and [`MAX_GENERATIONS`]).
    pub fn build(db: &dyn ReadDb, handle: &str, generations: usize) -> Option<Self> {
        let generations = generations.clamp(MIN_GENERATIONS, MAX_GENERATIONS);
        let person = db.get_person_from_handle(handle).ok()?;
        let mut tree = Pedigree {
            generations,
            boxes: vec![None; (1 << generations) - 1],
            depth: 0,
            children: Vec::new(),
        };
        tree.find_tree(db, &person, 0, 1, false);
        tree.children = find_children(db, &person)
            .unwrap_or_default()
            .iter()
            .filter_map(|h| db.get_person_from_handle(h).ok())
            .map(|child| sheet::card(db, &child))
            .collect();
        Some(tree)
    }

    /// `find_tree`: put `person` at `index` and their parents after them, generation `depth` (from 1).
    fn find_tree(
        &mut self,
        db: &dyn ReadDb,
        person: &Person,
        index: usize,
        depth: usize,
        val: bool,
    ) {
        if depth > self.generations {
            return;
        }
        self.depth = self.depth.max(depth);
        // Gramps shows a relationship loop as an error and takes the person as dead.
        let alive = probably_alive(person, db, None, 0, None, None, None)
            .map(|a| a.alive)
            .unwrap_or(false);
        let (fill, border) = color_graph_box(alive, Some(person.get_gender()));
        let (_, sourcing) = sheet::list_extras(db, person.handle.as_deref().unwrap_or_default());
        self.boxes[index] = Some(PedigreeBox {
            card: sheet::card(db, person),
            alive,
            birth: val,
            fill: hex(&fill),
            border: hex(&border),
            sourcing,
        });
        let Some(family) = person
            .get_parent_family_handle_list()
            .first()
            .and_then(|h| db.get_family_from_handle(h).ok())
        else {
            return;
        };
        let Some(child_ref) = family
            .get_child_ref_list()
            .iter()
            .find(|c| c.r#ref.is_some() && c.r#ref == person.handle)
        else {
            return;
        };
        let mrel = child_ref.mrel.value() == ChildRefType::BIRTH;
        let frel = child_ref.frel.value() == ChildRefType::BIRTH;
        if let Some(father) = family
            .get_father_handle()
            .and_then(|h| db.get_person_from_handle(h).ok())
        {
            self.find_tree(db, &father, 2 * index + 1, depth + 1, frel);
        }
        if let Some(mother) = family
            .get_mother_handle()
            .and_then(|h| db.get_person_from_handle(h).ok())
        {
            self.find_tree(db, &mother, 2 * index + 2, depth + 1, mrel);
        }
    }

    /// The generation of slot `index`, from 0 for the person.
    pub fn generation_of(index: usize) -> usize {
        (usize::BITS - (index + 1).leading_zeros() - 1) as usize
    }
}
