//! The "Normalise places" tool, a Saga addition (`saga_calc::tool::normalizeplaces`), on synthetic titles, a synthetic tree and a synthetic Wikidata (`FakeLookup`): no network.

use std::collections::HashMap;

use saga_calc::tool::normalizeplaces::{
    Found, NodeKind, Options, Parsed, TRANSACTION, apply, build_plan, collect, former_until, key,
    resolve, split_title, suggest, suggestion_type,
};
use saga_calc::tool::wikidata::{
    Claim, Entity, LookupError, LookupStatus, PlaceLookup, Rank, Stage, Ymd,
};
use saga_db::generic::DbGeneric;
use saga_model::event::Event;
use saga_model::grampstype::GrampsType;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placetype::PlaceType;

fn parsed(text: &str) -> Parsed {
    split_title(text).expect("a name")
}

#[test]
fn split_title_reads_geneanet_titles() {
    let p = parsed("Villeneuve, 99001, Dept X, Région Y, Pays Z");
    assert_eq!(p.commune, "Villeneuve");
    assert_eq!(p.codes, ["99001"]);
    assert_eq!(p.context, ["Dept X", "Région Y", "Pays Z"]);
    assert!(p.localities.is_empty());
}

#[test]
fn split_title_reads_lieux_dits() {
    let p = parsed("la métairie - Le Moulin - Villeneuve-sur-Mer, 99001, Dept X");
    assert_eq!(p.commune, "Villeneuve-sur-Mer");
    assert_eq!(p.localities, ["la métairie", "Le Moulin"]);
    // A name before the commune and its code is a lieu-dit too.
    let p = parsed("Kerbras, Plouvent, 99123, Dept X");
    assert_eq!(
        (p.commune.as_str(), p.localities.as_slice()),
        ("Plouvent", &["Kerbras".to_owned()][..])
    );
    // A hyphen inside a name does not split; a dash with one space does.
    let p = parsed("Noyer- Saint-Jean-du-Bois, 99680");
    assert_eq!(
        (p.commune.as_str(), p.localities.as_slice()),
        ("Saint-Jean-du-Bois", &["Noyer".to_owned()][..])
    );
}

#[test]
fn split_title_reads_the_odd_forms() {
    let p = parsed("Villeneuve..99001..99500..(Arrondissement)..Dept X..Pays Z");
    assert_eq!(p.commune, "Villeneuve");
    assert_eq!(p.codes, ["99001", "99500"]);
    assert_eq!(p.context, ["Dept X", "Pays Z", "Arrondissement"]);
    let p = parsed("Bourg (Dept X )");
    assert_eq!(
        (p.commune.as_str(), p.context.as_slice()),
        ("Bourg", &["Dept X".to_owned()][..])
    );
    let p = parsed("Moulin Neuf - Saint-Jean 99238, Dept X");
    assert_eq!(p.commune, "Saint-Jean");
    assert_eq!(p.codes, ["99238"]);
    // A two-digit code is a département: the commune stays the first field.
    let p = parsed("Bourg,Dept X,99");
    assert_eq!(
        (p.commune.as_str(), p.codes.as_slice()),
        ("Bourg", &["99".to_owned()][..])
    );
    assert!(split_title("99001").is_none());
}

// ---- A synthetic Wikidata -------------------------------------------------------

fn claim(item: &str, start: Option<i64>, end: Option<i64>) -> Claim {
    let ymd = |year| Ymd {
        year,
        month: 0,
        day: 0,
    };
    Claim {
        item: item.to_owned(),
        rank: Rank::Normal,
        start: start.map(ymd),
        end: end.map(ymd),
    }
}

fn entity(
    id: &str,
    label: &str,
    class: &str,
    located_in: Vec<Claim>,
    codes: &[(&str, &str)],
) -> Entity {
    let mut e = Entity {
        id: id.to_owned(),
        ..Entity::default()
    };
    e.labels.insert("fr".to_owned(), label.to_owned());
    e.instance_of = vec![claim(class, None, None)];
    e.located_in = located_in;
    for (property, value) in codes {
        e.codes
            .entry((*property).to_owned())
            .or_default()
            .push((*value).to_owned());
    }
    e
}

/// Country Q1; regions Q2 (until 2016) and Q3 (from 2016); département Q4 in both, and in the country from 1790; communes Q10 (Villeneuve, INSEE 99001, postal 99500) and Q11 (Autreville, postal 99500); Q12, a commune named Villeneuve in another département Q5.
struct FakeLookup {
    entities: HashMap<String, Entity>,
    names: HashMap<String, Vec<String>>,
    requests: usize,
}

impl FakeLookup {
    fn new() -> Self {
        let mut list = vec![
            entity("Q1", "Pays Z", "Q6256", vec![], &[("P297", "ZZ")]),
            entity(
                "Q2",
                "Région Y",
                "Q36784",
                vec![claim("Q1", None, None)],
                &[],
            ),
            entity(
                "Q3",
                "Région Neuve",
                "Q36784",
                vec![claim("Q1", None, None)],
                &[],
            ),
            entity(
                "Q4",
                "Dept X",
                "Q6465",
                vec![
                    claim("Q3", Some(2016), None),
                    claim("Q2", Some(1960), Some(2016)),
                    claim("Q1", Some(1790), None),
                ],
                &[("P2586", "99")],
            ),
            entity("Q5", "Dept W", "Q6465", vec![claim("Q1", None, None)], &[]),
            entity(
                "Q9",
                "arrondissement",
                "Q194203",
                vec![claim("Q4", None, None)],
                &[],
            ),
            entity(
                "Q10",
                "Villeneuve",
                "Q484170",
                vec![claim("Q9", None, None)],
                &[("P374", "99001"), ("P281", "99500")],
            ),
            entity(
                "Q11",
                "Autreville",
                "Q484170",
                vec![claim("Q4", None, None)],
                &[("P374", "99002"), ("P281", "99500")],
            ),
            entity(
                "Q12",
                "Villeneuve",
                "Q484170",
                vec![claim("Q5", None, None)],
                &[("P374", "98001")],
            ),
        ];
        list[6].coordinates = Some((49.5, 3.25));
        list[6]
            .labels
            .insert("nl".to_owned(), "Nieuwstad".to_owned());
        let entities: HashMap<String, Entity> =
            list.into_iter().map(|e| (e.id.clone(), e)).collect();
        let mut names: HashMap<String, Vec<String>> = HashMap::new();
        for e in entities.values() {
            for n in e.labels.values() {
                names.entry(key(n)).or_default().push(e.id.clone());
            }
        }
        for ids in names.values_mut() {
            ids.sort();
        }
        FakeLookup {
            entities,
            names,
            requests: 0,
        }
    }
}

impl PlaceLookup for FakeLookup {
    fn by_code(&mut self, property: &str, code: &str) -> Result<Vec<String>, LookupError> {
        self.requests += 1;
        let mut ids: Vec<String> = self
            .entities
            .values()
            .filter(|e| {
                e.codes
                    .get(property)
                    .is_some_and(|v| v.iter().any(|c| c == code))
            })
            .map(|e| e.id.clone())
            .collect();
        ids.sort();
        Ok(ids)
    }
    fn by_name(&mut self, name: &str, _language: &str) -> Result<Vec<String>, LookupError> {
        self.requests += 1;
        Ok(self.names.get(&key(name)).cloned().unwrap_or_default())
    }
    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, LookupError> {
        self.requests += 1;
        Ok(ids
            .iter()
            .filter_map(|id| self.entities.get(id).cloned())
            .collect())
    }
}

// ---- A synthetic tree -----------------------------------------------------------

const TITLES: [&str; 8] = [
    "Villeneuve, 99001, Dept X, Région Y, Pays Z",
    "VILLENEUVE, 99500, Dept X, Région Y, PAYS Z",
    "Le Moulin - Villeneuve, 99001, Dept X",
    "le moulin - Villeneuve, 99001, Dept X, Pays Z",
    "La Fontenelle - Villeneuve, 99001, Dept X",
    "La Fontenele - Villeneuve, 99001, Dept X",
    "Inconnu, Dept X, Région Y",
    "Nulle Part",
];

/// One place per title, P0000 to P0007, each used by one event.
fn tree() -> DbGeneric {
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    for title in TITLES {
        let mut place = Place::new();
        place.name = PlaceName {
            value: title.to_owned(),
            ..PlaceName::new()
        };
        let handle = db.add_place(&mut place, &mut trans, true).unwrap();
        let mut event = Event::new();
        event.place = handle;
        db.add_event(&mut event, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    db
}

fn places(db: &DbGeneric) -> Vec<Place> {
    let mut all: Vec<Place> = db.iter_objects::<Place>().map(Result::unwrap).collect();
    all.sort_by(|a, b| a.gramps_id.cmp(&b.gramps_id));
    all
}

fn by_name<'a>(all: &'a [Place], name: &str) -> &'a Place {
    all.iter()
        .find(|p| p.name.value == name)
        .unwrap_or_else(|| panic!("no place {name}"))
}

#[test]
fn resolve_finds_communes_by_code_postal_code_and_name() {
    let db = tree();
    let collected = collect(&db).unwrap();
    assert_eq!(collected.candidates.len(), 8);
    let mut lookup = FakeLookup::new();
    let status = LookupStatus::default();
    let resolution = resolve(&collected.candidates, &mut lookup, &status).unwrap();
    // The status ends on the communes, all done, with no pause.
    {
        let state = status.lock();
        assert_eq!(state.stage, Stage::Communes);
        assert!(state.total > 0 && state.done == state.total);
        assert!(!state.current.is_empty() && state.pause.is_none());
    }
    let item = |i: usize| match &resolution.found[i] {
        Found::Item { id, certain, .. } => Some((id.as_str(), *certain)),
        _ => None,
    };
    // By INSEE code, by postal code shared with another commune (the name tells), and through the lieu-dit's commune.
    assert_eq!(item(0), Some(("Q10", true)));
    assert_eq!(item(1), Some(("Q10", true)));
    assert_eq!(item(2), Some(("Q10", true)));
    assert_eq!(resolution.found[6], Found::NotFound);
    assert_eq!(resolution.found[7], Found::NotFound);
}

#[test]
fn resolve_chooses_by_context_between_namesakes() {
    let mut lookup = FakeLookup::new();
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    for title in ["Villeneuve, Dept W, Pays Z", "Villeneuve"] {
        let mut place = Place::new();
        place.name.value = title.to_owned();
        db.add_place(&mut place, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    let collected = collect(&db).unwrap();
    let resolution = resolve(&collected.candidates, &mut lookup, &LookupStatus::default()).unwrap();
    assert!(matches!(&resolution.found[0], Found::Item { id, certain: true, .. } if id == "Q12"));
    assert!(matches!(&resolution.found[1], Found::Ambiguous(ids) if ids.len() == 2));
}

#[test]
fn build_plan_makes_the_hierarchy_and_merges() {
    let db = tree();
    let collected = collect(&db).unwrap();
    let resolution = resolve(
        &collected.candidates,
        &mut FakeLookup::new(),
        &LookupStatus::default(),
    )
    .unwrap();
    let plan = build_plan(&collected, &resolution, &Options::default());
    let node = |key: &str| {
        plan.nodes
            .iter()
            .find(|n| n.key == key)
            .unwrap_or_else(|| panic!("no node {key}"))
    };
    // The arrondissement is gone through; the département's links are dated, the earliest open towards the past.
    let villeneuve = node("Q10");
    assert_eq!(villeneuve.parents.len(), 1);
    assert_eq!(villeneuve.parents[0].key, "Q4");
    assert_eq!(villeneuve.code, "99001");
    assert_eq!(
        (villeneuve.lat.as_str(), villeneuve.long.as_str()),
        ("49.5", "3.25")
    );
    assert_eq!(
        villeneuve.alt_names,
        [("Nieuwstad".to_owned(), "nl".to_owned())]
    );
    assert_eq!(villeneuve.title, "Villeneuve, Dept X, Région Neuve, Pays Z");
    let merged: Vec<&str> = villeneuve
        .originals
        .iter()
        .map(|m| m.original.place.gramps_id.as_str())
        .collect();
    assert_eq!(merged, ["P0000", "P0001"]);
    let dept = node("Q4");
    let keys: Vec<&str> = dept.parents.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["Q3", "Q2", "Q1"]);
    assert_eq!(dept.parents[2].start, None);
    // The lieux-dits: the same key merges, a letter apart is proposed as doubtful.
    let moulin = node("Q10/lemoulin");
    assert_eq!(moulin.kind, NodeKind::Locality);
    assert_eq!(moulin.name, "Le Moulin");
    assert_eq!(moulin.originals.len(), 2);
    assert!(moulin.originals.iter().all(|m| !m.doubtful));
    let fontenelle: Vec<_> = plan
        .nodes
        .iter()
        .filter(|n| n.key.starts_with("Q10/lafonten"))
        .collect();
    assert_eq!(fontenelle.len(), 1);
    assert_eq!(
        fontenelle[0]
            .originals
            .iter()
            .filter(|m| m.doubtful)
            .count(),
        1
    );
    // Not found, but its context names a département: placed under it, doubtful. Not found and no context: left alone.
    let unknown = node("Q4/inconnu");
    assert!(unknown.originals.iter().all(|m| m.doubtful));
    assert_eq!(plan.left_alone.len(), 1);
    assert_eq!(plan.left_alone[0].original.text, "Nulle Part");
    // Unticking the doubtful ones leaves them out.
    let plan = plan.without(&plan.doubtful());
    assert!(plan.nodes.iter().all(|n| n.key != "Q4/inconnu"));
    assert_eq!(plan.summary().merged, 2);
}

#[test]
fn apply_writes_the_hierarchy_and_merges_the_duplicates() {
    let mut db = tree();
    let collected = collect(&db).unwrap();
    let resolution = resolve(
        &collected.candidates,
        &mut FakeLookup::new(),
        &LookupStatus::default(),
    )
    .unwrap();
    let plan = build_plan(&collected, &resolution, &Options::default());
    let plan = plan.without(&plan.doubtful());
    let done = apply(&mut db, &plan, TRANSACTION).unwrap();
    assert_eq!(done.merged, 2);
    let all = places(&db);
    // P0001 and P0003 merged into P0000 and P0002; P0004 and P0005, doubtful, untouched; P0006 untouched; four places created.
    assert!(
        all.iter()
            .all(|p| !matches!(p.gramps_id.as_deref(), Some("P0001" | "P0003")))
    );
    let villeneuve = by_name(&all, "Villeneuve");
    assert_eq!(villeneuve.gramps_id.as_deref(), Some("P0000"));
    assert_eq!(villeneuve.place_type.xml_str(), "Commune");
    assert_eq!(villeneuve.code, "99001");
    assert_eq!(villeneuve.urls[0].path, "https://www.wikidata.org/wiki/Q10");
    let dept = by_name(&all, "Dept X");
    assert_eq!(dept.place_type.value(), PlaceType::DEPARTMENT);
    assert_eq!(
        villeneuve.placeref_list[0].r#ref.as_deref(),
        dept.handle.as_deref()
    );
    assert_eq!(dept.placeref_list.len(), 3);
    assert!(!dept.placeref_list[0].date.is_empty());
    let moulin = by_name(&all, "Le Moulin");
    assert_eq!(moulin.gramps_id.as_deref(), Some("P0002"));
    assert_eq!(moulin.place_type.value(), PlaceType::LOCALITY);
    assert_eq!(moulin.placeref_list[0].r#ref, villeneuve.handle);
    assert_eq!(
        by_name(&all, "Inconnu, Dept X, Région Y")
            .placeref_list
            .len(),
        0
    );
    // The events of the merged places now use the places kept.
    let events: Vec<Event> = db.iter_objects::<Event>().map(Result::unwrap).collect();
    let on = |handle: &Option<String>| {
        events
            .iter()
            .filter(|e| Some(&e.place) == handle.as_ref())
            .count()
    };
    assert_eq!(on(&villeneuve.handle), 2);
    assert_eq!(on(&moulin.handle), 2);
    assert_eq!(all.len(), 8 - 2 + 4);
    // A second run changes nothing it already did: the places of the first are found by their Wikidata link.
    let collected = collect(&db).unwrap();
    assert!(collected.by_item.contains_key("Q10") && collected.by_item.contains_key("Q4"));
}

#[test]
fn apply_is_one_undoable_transaction() {
    let mut db = tree();
    let before = places(&db);
    let collected = collect(&db).unwrap();
    let resolution = resolve(
        &collected.candidates,
        &mut FakeLookup::new(),
        &LookupStatus::default(),
    )
    .unwrap();
    let plan = build_plan(&collected, &resolution, &Options::default());
    apply(&mut db, &plan, TRANSACTION).unwrap();
    assert!(db.undo().unwrap());
    assert_eq!(places(&db), before);
}

/// What the place editor's "Suggest with Wikidata" gives: the communes of the name, the one in the département the text names first, with its official name, code, coordinates, names in other languages and the places that enclose it today.
#[test]
fn suggest_gives_the_best_fit_first() {
    let mut lookup = FakeLookup::new();
    let found = suggest("Villeneuve, Dept X", &mut lookup, &Options::default()).unwrap();
    let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["Q10", "Q12"]);
    let best = &found[0];
    assert_eq!(
        (best.name.as_str(), best.lang.as_str()),
        ("Villeneuve", "fr")
    );
    assert_eq!(best.alt_names, [("Nieuwstad".to_owned(), "nl".to_owned())]);
    assert_eq!(
        (best.code.as_str(), best.lat.as_str(), best.long.as_str()),
        ("99001", "49.5", "3.25")
    );
    // Through the arrondissement, which the hierarchy does not keep; the département's current region.
    let enclosing: Vec<&str> = best.enclosing.iter().map(|(_, n)| n.as_str()).collect();
    assert_eq!(enclosing, ["Dept X", "Région Neuve", "Pays Z"]);
    assert_eq!(best.context(), "Dept X, Région Neuve, Pays Z · 99001");
    assert_eq!(
        suggestion_type(best, &Options::default()).string(),
        "Commune"
    );
    // A postal code that is another commune's INSEE code: the commune of the name comes first.
    let found = suggest(
        "Autreville, 99001, Dept X",
        &mut lookup,
        &Options::default(),
    )
    .unwrap();
    assert_eq!(found[0].id, "Q11");
    let found = suggest(
        "Villeneuve, 99500, Dept X",
        &mut lookup,
        &Options::default(),
    )
    .unwrap();
    assert_eq!(found[0].id, "Q10");
    // A code finds its commune, whatever the name; a département is suggested too.
    let found = suggest("Autre nom, 99002", &mut lookup, &Options::default()).unwrap();
    assert_eq!(found[0].id, "Q11");
    let found = suggest("Dept X", &mut lookup, &Options::default()).unwrap();
    assert_eq!((found[0].id.as_str(), found[0].code.as_str()), ("Q4", "99"));
    assert!(
        suggest("Nulle Part", &mut lookup, &Options::default())
            .unwrap()
            .is_empty()
    );
    // A place of a kind the hierarchy does not keep, that bears the name, rather than the commune of the postal code.
    let region = entity(
        "Q20",
        "Pays Ancien",
        "Q1620908",
        vec![claim("Q1", None, None)],
        &[],
    );
    lookup
        .names
        .entry(key("Pays Ancien"))
        .or_default()
        .push("Q20".to_owned());
    lookup.entities.insert("Q20".to_owned(), region);
    let found = suggest(
        "Pays Ancien, 99500, Dept X",
        &mut lookup,
        &Options::default(),
    )
    .unwrap();
    let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["Q20"]);
    assert_eq!(found[0].level, None);
    assert_eq!(
        suggestion_type(&found[0], &Options::default()).string(),
        "Unknown"
    );
}

/// Of namesakes, the current place is kept rather than the former commune merged into it (Wikidata keeps both, with the same INSEE code), and the place rather than a part of it of the same name (a Belgian section inside its municipality); a former place alone is still found.
#[test]
fn namesakes_keep_the_current_place() {
    let mut lookup = FakeLookup::new();
    let mut former = entity(
        "Q13",
        "Villeneuve",
        "Q484170",
        vec![claim("Q4", None, None)],
        &[("P374", "99001")],
    );
    former.instance_of[0].end = Some(Ymd {
        year: 1943,
        month: 2,
        day: 18,
    });
    let section = entity(
        "Q14",
        "Villeneuve",
        "Q2785216",
        vec![claim("Q10", None, None)],
        &[],
    );
    let lone = {
        let mut e = entity(
            "Q15",
            "Vieilleville",
            "Q484170",
            vec![claim("Q4", None, None)],
            &[],
        );
        e.instance_of[0].end = Some(Ymd {
            year: 1973,
            month: 0,
            day: 0,
        });
        e
    };
    for e in [former, section, lone] {
        for n in e.labels.values() {
            lookup.names.entry(key(n)).or_default().push(e.id.clone());
        }
        lookup.entities.insert(e.id.clone(), e);
    }
    assert_eq!(
        former_until(&lookup.entities["Q13"]).map(|d| d.year),
        Some(1943)
    );
    assert!(former_until(&lookup.entities["Q10"]).is_none());
    let found = suggest("Villeneuve, Dept X", &mut lookup, &Options::default()).unwrap();
    let ids: Vec<&str> = found.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, ["Q10", "Q12"]);
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    for title in ["Villeneuve, 99001, Dept X", "Vieilleville, Dept X"] {
        let mut place = Place::new();
        place.name = PlaceName {
            value: title.to_owned(),
            ..PlaceName::new()
        };
        db.add_place(&mut place, &mut trans, true).unwrap();
    }
    db.transaction_commit(&mut trans).unwrap();
    let collected = collect(&db).unwrap();
    let resolution = resolve(&collected.candidates, &mut lookup, &LookupStatus::default()).unwrap();
    assert!(matches!(&resolution.found[0], Found::Item { id, certain: true, .. } if id == "Q10"));
    assert!(matches!(&resolution.found[1], Found::Item { id, .. } if id == "Q15"));
    let found = suggest("Vieilleville", &mut lookup, &Options::default()).unwrap();
    assert_eq!(found[0].former_until, Some(1973));
}
