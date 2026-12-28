//! The ancestor tree of the D4 mockup, as data: the active person's ancestors over a number of generations, then their children.
//!
//! Ports `PedigreeView.find_tree` of gramps/plugins/view/pedigreeview.py: the ancestors in a list where the person at `i` has their father at `2i + 1` and their mother at `2i + 2`, through each person's first parent family, with whether each parent is a birth parent (Gramps draws the other lines dashed) and `probably_alive` for the box colours (`crate::tree::graph_colors`). The children are those of `find_children` (gramps/gen/utils/db.py), as Gramps' pedigree view lists them beside the active person. The layout, the sourcing dots and the preview are Saga's (`port/notes.md`, M7).

use saga_calc::ReadDb;
use saga_calc::alive::probably_alive;
use saga_calc::relationship::{
    REL_FATHER, REL_FATHER_NOTBIRTH, REL_MOTHER, REL_MOTHER_NOTBIRTH, get_relationship_calculator,
    only_birth,
};
use saga_calc::utils_db::{find_children, get_marriage_or_fallback};
use saga_model::childreftype::ChildRefType;
use saga_model::datebase::get_date;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use crate::person::sheet::model::{self as sheet, PersonCard, Sourcing};

/// The fewest and most generations the tree shows.
pub const MIN_GENERATIONS: usize = 2;
pub const MAX_GENERATIONS: usize = 8;

/// Who a person already has, for the tree's menu: it offers to add a father or a mother only when the person has none, and a sibling only when they have a parent family (a Saga addition).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kin {
    pub father: bool,
    pub mother: bool,
    /// Whether the person is a child of a family.
    pub parents: bool,
}

impl Kin {
    /// What `person`'s main parent family holds (`get_main_parents_family_handle`, the family the menu's "Add the father" opens).
    pub fn of(db: &dyn ReadDb, person: &Person) -> Kin {
        let family = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok());
        Kin {
            father: family
                .as_ref()
                .is_some_and(|f| f.get_father_handle().is_some()),
            mother: family
                .as_ref()
                .is_some_and(|f| f.get_mother_handle().is_some()),
            parents: family.is_some(),
        }
    }
}

/// A person's box in the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedigreeBox {
    pub card: PersonCard,
    /// The name in two parts, for the boxes and wedges that write it on two lines.
    pub given: String,
    pub surname: String,
    pub alive: bool,
    /// Whether the line to the child is a birth relationship (`ChildRefType.BIRTH`); Gramps' `val`, false for the person.
    pub birth: bool,
    /// The box's fill and border colours: Saga's palette (`crate::ui::theme::tree_box`) in place of `color_graph_box`.
    pub fill: u32,
    pub border: u32,
    pub sourcing: Sourcing,
    /// Whether the person has a father or a mother in their first parent family: the view marks it on the last generation, whose parents are not drawn (a Saga addition).
    pub has_parents: bool,
    pub kin: Kin,
    /// The first media of the person when it is an image: the box's picture, with "Show images".
    pub photo: Option<sheet::MediaLine>,
    /// The colour of the person's first coloured tag, with "Show tags".
    pub tag_color: Option<u32>,
    /// The date of the marriage of the person's parents (or of the event standing for it), which the tree writes between them with "Show marriage data".
    pub parents_marriage: Option<String>,
}

/// A spouse of the person, with the date of their marriage, for the extended style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpouseLine {
    pub card: PersonCard,
    pub marriage: Option<String>,
}

/// The given name and the surname of a person: the two sides of the comma of the displayed name, whose capitals follow the user's name format, or the person's own names when the format has no comma.
fn name_parts(displayed: &str, person: &Person) -> (String, String) {
    if let Some((surname, given)) = displayed.split_once(", ") {
        return (given.to_owned(), surname.to_owned());
    }
    let name = person.get_primary_name();
    (name.get_first_name().to_owned(), name.get_surname())
}

/// The colour of a person's first tag that has one: Gramps writes tag colours as `#RRRRGGGGBBBB` or `#RRGGBB`.
pub fn tag_color(db: &dyn ReadDb, person: &Person) -> Option<u32> {
    person
        .tag_list
        .iter()
        .filter_map(|h| db.get_tag_from_handle(h).ok())
        .find_map(|tag| parse_color(tag.get_color()))
}

/// A colour of `#RRGGBB` or `#RRRRGGGGBBBB`.
pub fn parse_color(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    let channel = |i: usize, width: usize| {
        u32::from_str_radix(digits.get(i * width..i * width + 2)?, 16).ok()
    };
    let width = match digits.len() {
        6 => 2,
        12 => 4,
        _ => return None,
    };
    Some((channel(0, width)? << 16) | (channel(1, width)? << 8) | channel(2, width)?)
}

/// The date of a family's marriage, or of the event standing for it.
fn marriage_date(db: &dyn ReadDb, family: &saga_model::family::Family) -> Option<String> {
    get_marriage_or_fallback(db, family, None)
        .ok()
        .flatten()
        .map(|found| get_date(&found.event))
        .filter(|d| !d.is_empty())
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
    /// For each child, whether they have children of their own (a Saga addition, marked by the view).
    pub child_has_children: Vec<bool>,
    pub child_kin: Vec<Kin>,
    /// The person's brothers and sisters, in the order of their main parent family (the extended style).
    pub siblings: Vec<PersonCard>,
    /// The person's spouses, in the order of their families (the extended style).
    pub spouses: Vec<SpouseLine>,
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
            child_has_children: Vec::new(),
            child_kin: Vec::new(),
            siblings: Vec::new(),
            spouses: Vec::new(),
        };
        tree.find_tree(db, &person, 0, 1, false);
        let children: Vec<Person> = find_children(db, &person)
            .unwrap_or_default()
            .iter()
            .filter_map(|h| db.get_person_from_handle(h).ok())
            .collect();
        tree.children = children.iter().map(|c| sheet::card(db, c)).collect();
        tree.child_has_children = children
            .iter()
            .map(|c| find_children(db, c).is_ok_and(|list| !list.is_empty()))
            .collect();
        tree.child_kin = children.iter().map(|c| Kin::of(db, c)).collect();
        tree.siblings = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok())
            .map(|family| {
                family
                    .get_child_ref_list()
                    .iter()
                    .filter_map(|c| c.r#ref.as_deref())
                    .filter(|h| Some(*h) != person.handle.as_deref())
                    .filter_map(|h| db.get_person_from_handle(h).ok())
                    .map(|p| sheet::card(db, &p))
                    .collect()
            })
            .unwrap_or_default();
        tree.spouses = person
            .get_family_handle_list()
            .iter()
            .filter_map(|h| db.get_family_from_handle(h).ok())
            .filter_map(|family| {
                let other = if family.get_father_handle() == person.handle.as_ref() {
                    family.get_mother_handle()
                } else {
                    family.get_father_handle()
                }?;
                let spouse = db.get_person_from_handle(other).ok()?;
                Some(SpouseLine {
                    card: sheet::card(db, &spouse),
                    marriage: marriage_date(db, &family),
                })
            })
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
        let (fill, border) = crate::tree::graph_colors::tree_box(alive, person.get_gender());
        let (_, sourcing) = sheet::list_extras(db, person.handle.as_deref().unwrap_or_default());
        let parent_family = person
            .get_parent_family_handle_list()
            .first()
            .and_then(|h| db.get_family_from_handle(h).ok());
        let has_parents = parent_family
            .as_ref()
            .is_some_and(|f| f.get_father_handle().is_some() || f.get_mother_handle().is_some());
        let card = sheet::card(db, person);
        let (given, surname) = name_parts(&card.name, person);
        self.boxes[index] = Some(PedigreeBox {
            card,
            given,
            surname,
            alive,
            birth: val,
            fill,
            border,
            sourcing,
            has_parents,
            kin: Kin::of(db, person),
            photo: sheet::portrait(db, person),
            tag_color: tag_color(db, person),
            parents_marriage: parent_family.as_ref().and_then(|f| marriage_date(db, f)),
        });
        let Some(family) = parent_family else {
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

    /// The generations to draw, at most [`Pedigree::generations`]: down to the last ancestor, with a generation of empty places after them when `unknown` people are shown. A person whose parents alone are known has no empty room for five generations.
    pub fn drawn_generations(&self, unknown: bool) -> usize {
        (self.depth + usize::from(unknown)).clamp(1, self.generations)
    }

    /// The slots from `index` down to the person, `index` first.
    pub fn line_of(mut index: usize) -> Vec<usize> {
        let mut line = vec![index];
        while index > 0 {
            index = (index - 1) / 2;
            line.push(index);
        }
        line
    }

    /// The relationship of the ancestor at `index` to the person, as the relationship calculator words it ("grandfather"); empty for the person.
    pub fn relationship(&self, index: usize) -> String {
        let (Some(Some(root)), Some(Some(other))) = (self.boxes.first(), self.boxes.get(index))
        else {
            return String::new();
        };
        let mut line = Self::line_of(index);
        line.pop();
        line.reverse();
        // The calculator's path: a letter a generation, a capital for a parent who is not a birth parent.
        let path: String = line
            .iter()
            .map(|&i| {
                let birth = self.boxes[i].as_ref().is_some_and(|b| b.birth);
                match (i % 2 == 1, birth) {
                    (true, true) => REL_FATHER,
                    (true, false) => REL_FATHER_NOTBIRTH,
                    (false, true) => REL_MOTHER,
                    (false, false) => REL_MOTHER_NOTBIRTH,
                }
            })
            .collect();
        if path.is_empty() {
            return String::new();
        }
        get_relationship_calculator(false, None)
            .language
            .get_single_relationship_string(
                line.len() as i64,
                0,
                root.card.gender,
                other.card.gender,
                &path,
                "",
                only_birth(&path),
                false,
                false,
            )
            .unwrap_or_default()
    }

    /// Who the person of `handle` already has, when the tree shows them.
    pub fn kin_of(&self, handle: &str) -> Option<Kin> {
        self.boxes
            .iter()
            .flatten()
            .find(|b| b.card.handle == handle)
            .map(|b| b.kin)
            .or_else(|| {
                self.children
                    .iter()
                    .position(|c| c.handle == handle)
                    .and_then(|i| self.child_kin.get(i).copied())
            })
    }

    /// The generation of slot `index`, from 0 for the person.
    pub fn generation_of(index: usize) -> usize {
        (usize::BITS - (index + 1).leading_zeros() - 1) as usize
    }
}
