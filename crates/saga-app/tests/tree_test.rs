//! The ancestor tree, the box and family colours and the Reorder Relationships dialog against what Gramps gives on example.gramps (`port/tools/oracle/tree_fixture.py`): `PedigreeView.find_tree` of gramps/plugins/view/pedigreeview.py, `color_graph_box` and `color_graph_family` of gramps/gui/utils.py, `Reorder` of gramps/gui/widgets/reorderfam.py.

mod common;

use common::{example_db, fixture};
use saga_app::family::reorder::{Reorder, move_child};
use saga_app::tree::graph_colors::{color_graph_box, color_graph_family, hex};
use saga_app::tree::pedigree::Pedigree;
use saga_calc::config::config;
use saga_model::childref::ChildRef;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::person::Gender;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

fn setup() {
    saga_app::i18n::init_language("en_US");
}

/// `color_graph_box` for every gender and alive status, in both colour schemes, then for an empty box.
#[test]
fn color_graph_box_matches_gramps() {
    let oracle = fixture("tree_oracle.json");
    let boxes = oracle["boxes"].as_object().unwrap();
    assert_eq!(boxes.len(), 20);
    for (key, expected) in boxes {
        let mut parts = key.split(' ');
        let scheme: i64 = parts.next().unwrap().parse().unwrap();
        let gender = parts
            .next()
            .unwrap()
            .parse::<i64>()
            .ok()
            .map(|code| Gender::try_from(code).unwrap());
        let alive = parts.next().unwrap() == "True";
        config()
            .set("colors.scheme", saga_calc::pyvalue::PyValue::Int(scheme))
            .unwrap();
        let (fill, border) = color_graph_box(alive, gender);
        assert_eq!(
            [fill, border],
            [expected[0].as_str().unwrap(), expected[1].as_str().unwrap()],
            "{key}"
        );
    }
    config()
        .set("colors.scheme", saga_calc::pyvalue::PyValue::Int(0))
        .unwrap();
    assert_eq!(hex("#b8cee6"), 0xb8cee6);
}

/// `color_graph_family` of every family, then of a family with a divorce.
#[test]
fn color_graph_family_matches_gramps() {
    setup();
    let mut db = example_db();
    let oracle = fixture("tree_oracle.json");
    let families = oracle["families"].as_object().unwrap();
    assert_eq!(families.len(), 750);
    for (saga_id, expected) in families {
        let family = db.get_family_from_saga_id(saga_id).unwrap().unwrap();
        let (fill, border) = color_graph_family(&db, &family);
        assert_eq!(
            [fill, border],
            [expected[0].as_str().unwrap(), expected[1].as_str().unwrap()],
            "{saga_id}"
        );
    }

    // A divorce with the family role, then with another role, which Gramps does not count.
    let mut family = db.get_family_from_saga_id("F0001").unwrap().unwrap();
    let mut trans = db.transaction_begin("divorce", false);
    let mut event = saga_model::event::Event::default();
    event.set_type(EventType::from_value(EventType::DIVORCE));
    let handle = db.add_event(&mut event, &mut trans, true).unwrap();
    let mut event_ref = EventRef {
        r#ref: Some(handle),
        ..Default::default()
    };
    event_ref.set_role(EventRoleType::from_value(EventRoleType::WITNESS));
    family.add_event_ref(event_ref);
    assert_eq!(color_graph_family(&db, &family).0, "#eeeeee");
    family
        .event_ref_list
        .last_mut()
        .unwrap()
        .set_role(EventRoleType::from_value(EventRoleType::FAMILY));
    db.commit_family(&mut family, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();
    assert_eq!(
        color_graph_family(&db, &family),
        ("#ffdede".to_owned(), "#ff7373".to_owned())
    );
}

/// The oracle's clock (`FIXED_TIME` of port/tools/oracle/gramps_cli.py), which `probably_alive` takes as today.
const FIXED_TIME: f64 = 1775692800.0;

/// `find_tree` over 5 generations, for every person: who is in each slot, the birth relationship to the child and the alive status, at the oracle's date.
#[test]
fn find_tree_matches_gramps() {
    setup();
    saga_db::clock::set_fixed(Some(FIXED_TIME));
    let db = example_db();
    let oracle = fixture("tree_oracle.json");
    let pedigrees = oracle["pedigrees"].as_object().unwrap();
    assert_eq!(pedigrees.len(), 2128);
    for (saga_id, expected) in pedigrees {
        let person = db.get_person_from_saga_id(saga_id).unwrap().unwrap();
        let tree = Pedigree::build(&db, person.handle.as_deref().unwrap(), 5).unwrap();
        assert_eq!(
            tree.depth as u64,
            expected["depth"].as_u64().unwrap(),
            "{saga_id}"
        );
        let slots = expected["slots"].as_array().unwrap();
        assert_eq!(tree.boxes.len(), slots.len());
        for (index, (slot, expected)) in tree.boxes.iter().zip(slots).enumerate() {
            let got = slot.as_ref().map(|b| {
                let id = db
                    .get_person_from_handle(&b.card.handle)
                    .unwrap()
                    .saga_id
                    .unwrap();
                serde_json::json!([id, b.birth, b.alive])
            });
            assert_eq!(
                got.as_ref().unwrap_or(&serde_json::Value::Null),
                expected,
                "{saga_id}, slot {index}"
            );
        }
    }
    saga_db::clock::set_fixed(None);
}

/// The tree's generations are bounded, its slots counted from the person, and the children are those of all the person's families.
#[test]
fn pedigree_layout_and_children() {
    setup();
    let db = example_db();
    let home = db.get_default_handle().unwrap();
    assert_eq!(Pedigree::build(&db, &home, 1).unwrap().generations, 2);
    assert_eq!(Pedigree::build(&db, &home, 20).unwrap().boxes.len(), 255);
    let tree = Pedigree::build(&db, &home, 4).unwrap();
    assert_eq!(tree.boxes.len(), 15);
    assert_eq!(
        (0..7).map(Pedigree::generation_of).collect::<Vec<_>>(),
        [0, 1, 1, 2, 2, 2, 2]
    );
    let root = tree.boxes[0].as_ref().unwrap();
    assert_eq!(root.card.name, "Garner von Zieliński, Lewis Anderson Sr");
    let children: usize = db
        .get_person_from_handle(&home)
        .unwrap()
        .get_family_handle_list()
        .iter()
        .map(|f| {
            db.get_family_from_handle(f)
                .unwrap()
                .get_child_ref_list()
                .len()
        })
        .sum();
    assert_eq!(tree.children.len(), children);
    let father = tree.boxes[1].as_ref().unwrap();
    assert_eq!(father.card.gender, Person::MALE);
    // Saga's palette, in place of Gramps' preferences.
    assert_eq!(
        (father.fill, father.border),
        saga_app::ui::theme::tree_box(father.alive, Person::MALE)
    );
    assert_eq!(father.fill, 0xe2e6ee);
}

/// The marks of more ancestors and descendants: a box has parents exactly when its parents are drawn, unless it is on the last generation; with two generations some of the last generation still have parents; each child's mark says whether they have children.
#[test]
fn pedigree_marks_more_ancestors_and_descendants() {
    setup();
    let db = example_db();
    let home = db.get_default_handle().unwrap();
    let tree = Pedigree::build(&db, &home, 4).unwrap();
    for (index, item) in tree.boxes.iter().enumerate() {
        let Some(item) = item else { continue };
        if Pedigree::generation_of(index) < 3 {
            let drawn = tree.boxes[2 * index + 1].is_some() || tree.boxes[2 * index + 2].is_some();
            assert_eq!(item.has_parents, drawn, "{}", item.card.name);
        }
    }
    let short = Pedigree::build(&db, &home, 2).unwrap();
    assert!(short.boxes[1..].iter().flatten().any(|b| b.has_parents));
    assert_eq!(tree.child_has_children.len(), tree.children.len());
    for (card, more) in tree.children.iter().zip(&tree.child_has_children) {
        let child = db.get_person_from_handle(&card.handle).unwrap();
        let has = child.get_family_handle_list().iter().any(|f| {
            !db.get_family_from_handle(f)
                .unwrap()
                .get_child_ref_list()
                .is_empty()
        });
        assert_eq!(*more, has, "{}", card.name);
    }
}

/// The rows of the Reorder Relationships dialog, for every person.
#[test]
fn reorder_rows_match_gramps() {
    setup();
    let db = example_db();
    let oracle = fixture("tree_oracle.json");
    for (saga_id, expected) in oracle["reorders"].as_object().unwrap() {
        let person = db.get_person_from_saga_id(saga_id).unwrap().unwrap();
        let reorder = Reorder::new(&db, person.handle.as_deref().unwrap()).unwrap();
        let parents: Vec<[&str; 2]> = reorder
            .parent_rows
            .iter()
            .map(|r| [r.father.as_str(), r.mother.as_str()])
            .collect();
        let families: Vec<[&str; 2]> = reorder
            .family_rows
            .iter()
            .map(|r| [r.spouse.as_str(), r.relationship.as_str()])
            .collect();
        assert_eq!(serde_json::json!(parents), expected["parents"], "{saga_id}");
        assert_eq!(
            serde_json::json!(families),
            expected["families"],
            "{saga_id}"
        );
    }
}

/// The up and down moves keep their guards, move the rows and the handles together, and give the person Gramps commits.
#[test]
fn reorder_moves() {
    setup();
    let db = example_db();
    let oracle = fixture("tree_oracle.json");
    let saga_id = oracle["reorders"]
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, rows)| rows["families"].as_array().unwrap().len() == 2)
        .map(|(id, _)| id.clone())
        .unwrap();
    let person = db.get_person_from_saga_id(&saga_id).unwrap().unwrap();
    let mut reorder = Reorder::new(&db, person.handle.as_deref().unwrap()).unwrap();
    assert!(reorder.enabled().1);
    let original = reorder.family_list.clone();
    reorder.fup(Some(0));
    reorder.fup(None);
    reorder.fdown(Some(1));
    assert_eq!(reorder.family_list, original, "the guards");
    reorder.fdown(Some(0));
    assert_eq!(
        reorder.family_list,
        [original[1].clone(), original[0].clone()]
    );
    assert_eq!(reorder.family_rows[0].handle, original[1]);
    assert_eq!(
        reorder.result().get_family_handle_list(),
        &reorder.family_list
    );
    reorder.fup(Some(1));
    assert_eq!(reorder.family_list, original);
    reorder.pup(Some(0));
    reorder.pdown(Some(0));
    assert_eq!(reorder.parent_list, *person.get_parent_family_handle_list());

    let children: Vec<ChildRef> = ["a", "b", "c"]
        .iter()
        .map(|h| ChildRef {
            r#ref: Some((*h).to_owned()),
            ..Default::default()
        })
        .collect();
    let order = |list: Vec<ChildRef>| {
        list.into_iter()
            .map(|c| c.r#ref.unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(order(move_child(&children, 0, 2)), ["b", "c", "a"]);
    assert_eq!(order(move_child(&children, 2, 0)), ["c", "a", "b"]);
    assert_eq!(order(move_child(&children, 1, 9)), ["a", "c", "b"]);
    assert_eq!(order(move_child(&children, 5, 0)), ["a", "b", "c"]);
}

/// The kin of the tree's people: who has a father, a mother and a parent family, which the menu reads.
#[test]
fn pedigree_kin() {
    setup();
    let db = example_db();
    let home = db.get_default_handle().unwrap();
    let tree = Pedigree::build(&db, &home, 4).unwrap();
    for item in tree.boxes.iter().flatten() {
        let person = db.get_person_from_handle(&item.card.handle).unwrap();
        assert_eq!(item.kin, saga_app::tree::pedigree::Kin::of(&db, &person));
        assert_eq!(tree.kin_of(&item.card.handle), Some(item.kin));
    }
    let root = tree.boxes[0].as_ref().unwrap();
    assert_eq!(root.kin.father, tree.boxes[1].is_some());
    assert_eq!(root.kin.mother, tree.boxes[2].is_some());
    assert_eq!(tree.child_kin.len(), tree.children.len());
    assert!(tree.child_kin.iter().all(|k| k.parents));
}

/// Tag colours as Gramps writes them, `#RRGGBB` or `#RRRRGGGGBBBB`, for "Show tags".
#[test]
fn pedigree_tag_colors() {
    use saga_app::tree::pedigree::parse_color;
    assert_eq!(parse_color("#ff8000"), Some(0xff8000));
    assert_eq!(parse_color("#FFFF80800000"), Some(0xff8000));
    assert_eq!(parse_color("#000000000000"), Some(0));
    assert_eq!(parse_color("red"), None);
}
