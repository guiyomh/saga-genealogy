//! The "Normalise sources" tool, a Saga addition (`saga_calc::tool::normalizesources`), on synthetic links and a synthetic tree.

use saga_calc::tool::normalizesources::{
    RegisterKind, TRANSACTION, WhyLeft, Wording, apply, build_plan, cite_link, find_urls,
    link_source, parse_link,
};
use saga_db::generic::DbGeneric;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};

const ARK_A: &str =
    "https://rechercher.patrimoines-archives.morbihan.fr/ark:/15049/vta0000000000a1/daogrp/0/13";
const ARK_A2: &str =
    "https://recherche.archives.morbihan.fr/ark:/15049/vta0000000000a1/daogrp/0/27";
const ARK_B: &str = "https://archives-numerisees.loire-atlantique.fr/v2/ark:/42067/g0000000000000000000000000000000b/00000000000000000000000000000000/14/YWQ0NF8yODM3XzA0NTMuanBn";
const TREE: &str = "https://gw.geneanet.org/someuser?n=martin&p=jean+louis&oc=0";
const UNKNOWN: &str = "https://example.org/record/12";

fn view(link: &str) -> (String, String, Option<u64>, RegisterKind) {
    let link = parse_link(link).expect("recognised");
    (
        link.site.key.to_owned(),
        link.register,
        link.view,
        link.kind,
    )
}

#[test]
fn parse_link_reads_ark_permalinks_by_their_authority() {
    assert_eq!(
        view(ARK_A),
        (
            "ad56".into(),
            "ark:/15049/vta0000000000a1".into(),
            Some(13),
            RegisterKind::Ark
        )
    );
    // Another host of the same authority is the same register.
    assert_eq!(view(ARK_A2).1, "ark:/15049/vta0000000000a1");
    assert_eq!(view(ARK_A2).2, Some(27));
    // The image name at the end gives the view.
    assert_eq!(
        view(ARK_B),
        (
            "ad44".into(),
            "ark:/42067/g0000000000000000000000000000000b".into(),
            Some(453),
            RegisterKind::Ark
        )
    );
    assert_eq!(
        view("https://www.archivesdepartementales76.net/ark:/50278/c0000/dao/0/11").2,
        Some(11)
    );
    assert_eq!(
        view("https://ressources.archives.oise.fr/v2/ark:/44803/c0000/88").2,
        Some(88)
    );
    assert_eq!(
        view("https://etatcivil-archives.vendee.fr/ark:/22574/s0000/5e03").2,
        None
    );
    // An unknown authority is not guessed.
    assert!(parse_link("https://archives.example.fr/ark:/99999/x/daogrp/0/1").is_none());
}

#[test]
fn parse_link_reads_the_other_sites() {
    assert_eq!(
        view("https://www.archinoe.fr/v2/ad44/visualiseur/registre.html?id=440000001"),
        (
            "ad44".into(),
            "ad44:registre:440000001".into(),
            None,
            RegisterKind::Register
        )
    );
    assert_eq!(
        view("https://www.geneanet.org/registres/view/1000001/146?current=1"),
        (
            "geneanet".into(),
            "geneanet:registres/1000001".into(),
            Some(146),
            RegisterKind::Register
        )
    );
    assert_eq!(
        view("https://agatha.arch.be/data/images/513/513_9999_999_1000001_000/0_0099"),
        (
            "agatha".into(),
            "agatha:513_9999_999_1000001_000".into(),
            Some(99),
            RegisterKind::Register
        )
    );
    let tree = parse_link(TREE).unwrap();
    assert_eq!(tree.register, "geneanet:someuser");
    assert_eq!(tree.kind, RegisterKind::Tree);
    assert_eq!(tree.label.as_deref(), Some("jean louis martin"));
    assert!(parse_link(UNKNOWN).is_none());
}

#[test]
fn find_urls_leaves_out_the_surrounding_punctuation() {
    let text = format!("Jean Martin someuser ({TREE}) ; see {ARK_A}.");
    let urls: Vec<&str> = find_urls(&text)
        .into_iter()
        .map(|(a, e)| &text[a..e])
        .collect();
    assert_eq!(urls, vec![TREE, ARK_A]);
}

/// A source with this title, cited once by a new person.
fn cited_source(db: &mut DbGeneric, title: &str) -> (String, String) {
    let mut trans = db.transaction_begin("setup", false);
    let mut source = Source::new();
    source.title = title.to_owned();
    let source_handle = db.add_source(&mut source, &mut trans, true).unwrap();
    let mut citation = Citation::new();
    citation.source_handle = Some(source_handle.clone());
    let citation_handle = db.add_citation(&mut citation, &mut trans, true).unwrap();
    let mut person = Person::new();
    person.add_citation(citation_handle.clone());
    let person_handle = db.add_person(&mut person, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    (citation_handle, person_handle)
}

fn tree() -> DbGeneric {
    let mut db = DbGeneric::new();
    cited_source(&mut db, ARK_A);
    cited_source(&mut db, ARK_A2);
    cited_source(&mut db, &format!("Jean Martin someuser ({TREE}) ; {ARK_B}"));
    cited_source(&mut db, UNKNOWN);
    cited_source(&mut db, "Parish register, no link");
    db
}

#[test]
fn build_plan_groups_the_links_by_register() {
    let db = tree();
    let plan = build_plan(&db, Wording::default()).unwrap();
    let tree = plan.tree();
    let keys: Vec<&str> = tree.iter().map(|r| r.site.key).collect();
    assert_eq!(keys, vec!["ad44", "ad56", "geneanet"]);
    let ad56 = &tree[1];
    assert_eq!(ad56.registers.len(), 1);
    assert_eq!(ad56.registers[0].citations.len(), 2);
    assert_eq!(ad56.registers[0].citations[0].page, "view 13");
    assert_eq!(ad56.registers[0].citations[1].page, "view 27");
    let geneanet = &tree[2].registers[0];
    assert_eq!(geneanet.title, "Geneanet, tree of someuser");
    assert_eq!(geneanet.citations[0].page, "jean louis martin");
    assert_eq!(
        geneanet.citations[0].note_text,
        format!("Jean Martin someuser\n{TREE}")
    );
    assert!(!geneanet.citations[0].copy);
    assert!(tree[0].registers[0].citations[0].copy);
    let summary = plan.summary();
    assert_eq!(summary.repositories_new, 3);
    assert_eq!(summary.sources_new, 3);
    assert_eq!(summary.citations_moved, 3);
    assert_eq!(summary.citations_new, 1);
    assert_eq!(summary.sources_removed, 3);
    assert_eq!(summary.unrecognised, 1);
    assert_eq!(plan.unrecognised[0].url, UNKNOWN);
}

#[test]
fn build_plan_writes_nothing() {
    let db = tree();
    let before = (db.get_number_of_sources(), db.get_number_of_citations());
    build_plan(&db, Wording::default()).unwrap();
    assert_eq!(
        (db.get_number_of_sources(), db.get_number_of_citations()),
        before
    );
    assert_eq!(db.get_number_of_repositories(), 0);
}

#[test]
fn apply_writes_the_plan() {
    let mut db = DbGeneric::new();
    let (citation, person) =
        cited_source(&mut db, &format!("Jean Martin someuser ({TREE}) ; {ARK_B}"));
    let plan = build_plan(&db, Wording::default()).unwrap();
    let applied = apply(&mut db, &plan, TRANSACTION).unwrap();
    assert_eq!(applied.repositories, 2);
    assert_eq!(applied.sources, 2);
    assert_eq!(applied.citations_moved, 1);
    assert_eq!(applied.citations_new, 1);
    assert_eq!(applied.sources_removed, 1);

    let repos: Vec<Repository> = db
        .iter_objects::<Repository>()
        .map(Result::unwrap)
        .collect();
    let geneanet = repos.iter().find(|r| r.name == "Geneanet").unwrap();
    assert_eq!(geneanet.r#type.value(), RepositoryType::WEBSITE);
    assert_eq!(geneanet.urls[0].path, "https://www.geneanet.org/");

    // The citation moved: its source is the tree's register, its page the person, its note the link.
    let moved = db.get_citation_from_handle(&citation).unwrap();
    let source = db
        .get_source_from_handle(moved.source_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(source.title, "Geneanet, tree of someuser");
    assert_eq!(source.attribute_list[0].r#type.xml_str(), "Register");
    assert_eq!(source.attribute_list[0].value, "geneanet:someuser");
    assert_eq!(
        source.reporef_list[0].r#ref.as_ref(),
        geneanet.handle.as_ref()
    );
    assert_eq!(moved.page, "jean louis martin");
    let note: Note = db.get_note_from_handle(&moved.note_list[0]).unwrap();
    assert_eq!(note.r#type.value(), NoteType::CITATION);
    assert_eq!(note.text.string, format!("Jean Martin someuser\n{TREE}"));
    let tag = &note.text.tags[0];
    assert_eq!(tag.name.value(), StyledTextTagType::LINK);
    assert_eq!(tag.value, Some(StyleValue::Str(TREE.to_owned())));
    let start = "Jean Martin someuser\n".chars().count() as i64;
    assert_eq!(
        tag.ranges,
        vec![(start, start + TREE.chars().count() as i64)]
    );

    // The copy for the second link is cited beside the original.
    let person = db.get_person_from_handle(&person).unwrap();
    assert_eq!(person.citation_list.len(), 2);
    assert_eq!(person.citation_list[0], citation);
    let copy = db
        .get_citation_from_handle(&person.citation_list[1])
        .unwrap();
    assert_eq!(copy.page, "view 453");
    let ark = db
        .get_source_from_handle(copy.source_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(ark.attribute_list[0].r#type.xml_str(), "ARK");
    assert_eq!(
        ark.attribute_list[0].value,
        "ark:/42067/g0000000000000000000000000000000b"
    );

    // The original source is gone, and a second run finds nothing to do.
    assert_eq!(db.get_number_of_sources(), 2);
    assert!(
        build_plan(&db, Wording::default())
            .unwrap()
            .moves
            .is_empty()
    );
}

#[test]
fn apply_reuses_the_registers_already_there() {
    let mut db = DbGeneric::new();
    cited_source(&mut db, ARK_A);
    let plan = build_plan(&db, Wording::default()).unwrap();
    apply(&mut db, &plan, TRANSACTION).unwrap();
    cited_source(&mut db, ARK_A2);
    let plan = build_plan(&db, Wording::default()).unwrap();
    let summary = plan.summary();
    assert_eq!(
        (summary.repositories_reused, summary.sources_reused),
        (1, 1)
    );
    assert_eq!((summary.repositories_new, summary.sources_new), (0, 0));
    apply(&mut db, &plan, TRANSACTION).unwrap();
    assert_eq!(db.get_number_of_repositories(), 1);
    assert_eq!(db.get_number_of_sources(), 1);
}

#[test]
fn apply_is_one_undoable_transaction() {
    let mut db = tree();
    let sorted = |db: &DbGeneric| {
        let mut all: Vec<Source> = db.iter_objects::<Source>().map(Result::unwrap).collect();
        all.sort_by(|a, b| a.saga_id.cmp(&b.saga_id));
        all
    };
    let before = sorted(&db);
    let plan = build_plan(&db, Wording::default()).unwrap();
    apply(&mut db, &plan, TRANSACTION).unwrap();
    assert!(db.undo().unwrap());
    assert_eq!(sorted(&db), before);
    assert_eq!(db.get_number_of_repositories(), 0);
    assert_eq!(db.get_number_of_notes(), 0);
}

#[test]
fn a_source_with_more_than_its_links_is_kept() {
    let mut db = DbGeneric::new();
    cited_source(&mut db, ARK_A);
    let mut trans = db.transaction_begin("setup", false);
    let mut source = db.iter_objects::<Source>().next().unwrap().unwrap();
    source.author = "Someone".to_owned();
    db.commit_source(&mut source, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();
    let plan = build_plan(&db, Wording::default()).unwrap();
    assert_eq!(
        plan.moves[0].kept_because.as_deref(),
        Some("author or publication")
    );
    apply(&mut db, &plan, TRANSACTION).unwrap();
    assert_eq!(db.get_number_of_sources(), 2);
}

#[test]
fn without_leaves_the_excluded_sources_alone() {
    let db = tree();
    let plan = build_plan(&db, Wording::default()).unwrap();
    let less = plan.without(&["ark:/42067/g0000000000000000000000000000000b".to_owned()]);
    // The source with the Geneanet link and that register is left out entirely.
    let keys: Vec<&str> = less.tree().iter().map(|r| r.site.key).collect();
    assert_eq!(keys, vec!["ad56"]);
    let less = plan.without(&["ad56".to_owned()]);
    assert_eq!(less.summary().sources_removed, 1);
    let mut db = db;
    apply(&mut db, &less, TRANSACTION).unwrap();
    let titles: Vec<String> = db
        .iter_objects::<Source>()
        .map(|s| s.unwrap().title)
        .collect();
    assert!(titles.contains(&ARK_A.to_owned()));
    assert!(titles.contains(&ARK_A2.to_owned()));
}

#[test]
fn the_wording_is_the_users() {
    let mut db = DbGeneric::new();
    cited_source(&mut db, ARK_A);
    let wording = Wording {
        view: "vue {n}".to_owned(),
        register_title: "{repository}, registre {key}".to_owned(),
        tree_title: "Geneanet, arbre de {user}".to_owned(),
        unnamed_title: "{repository}, actes sans registre".to_owned(),
    };
    let plan = build_plan(&db, wording).unwrap();
    let register = &plan.tree()[0].registers[0];
    assert_eq!(
        register.title,
        "Archives départementales du Morbihan, registre ark:/15049/vta0000000000a1"
    );
    assert_eq!(register.citations[0].page, "vue 13");
}

/// A register's provisional title says what its records are about: the places and years of the events its citations source.
#[test]
fn the_provisional_title_comes_from_the_records() {
    use saga_model::citationbase::CitationBase as _;
    use saga_model::place::Place;
    use saga_model::placename::PlaceName;
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    let mut place = Place::new();
    let mut name = PlaceName::new();
    name.set_value("Soissons".to_owned());
    place.set_name(name);
    let place = db.add_place(&mut place, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    for (url, year) in [(ARK_A, 1789), (ARK_A2, 1792)] {
        let (citation, _) = cited_source(&mut db, url);
        let mut trans = db.transaction_begin("setup", false);
        let mut event = saga_model::event::Event::new();
        event.place = place.clone();
        event.date.set_year(year);
        event.add_citation(citation);
        db.add_event(&mut event, &mut trans, true).unwrap();
        db.transaction_commit(&mut trans).unwrap();
    }
    cited_source(&mut db, ARK_B);
    let plan = build_plan(&db, Wording::default()).unwrap();
    let titles: Vec<String> = plan
        .tree()
        .iter()
        .flat_map(|r| r.registers.iter().map(|g| g.title.clone()))
        .collect();
    assert_eq!(
        titles,
        vec![
            "Archives départementales de Loire-Atlantique, register ark:/42067/g0000000000000000000000000000000b".to_owned(),
            "Archives départementales du Morbihan — Soissons, 1789–1792".to_owned(),
        ]
    );
}

/// A link pasted by the user: what it cites is shown before anything is written, then the site, the register, the view and the link are kept as a run of the tool keeps them, so that a run after it finds nothing to do.
#[test]
fn a_pasted_link_is_cited_as_a_run_does() {
    let wording = Wording::default();
    let shown = link_source(ARK_A, &wording).unwrap();
    assert_eq!(
        shown.register.as_deref(),
        Some("ark:/15049/vta0000000000a1")
    );
    assert_eq!(shown.page, "view 13");
    let other = link_source(UNKNOWN, &wording).unwrap();
    assert_eq!((other.site.as_str(), other.register), ("example.org", None));
    assert_eq!(link_source("A family book", &wording), None);

    let mut db = DbGeneric::new();
    let cited = db
        .with_txn("cite", |db, trans| {
            assert_eq!(
                cite_link(db, "no link", wording.clone(), None, trans)?,
                None
            );
            let first = cite_link(db, ARK_A, wording.clone(), Some("Laon, 1893"), trans)?;
            // Another host and another view of the same register.
            let second = cite_link(db, ARK_A2, wording.clone(), None, trans)?;
            Ok::<_, saga_db::generic::DbError>([first.unwrap(), second.unwrap()])
        })
        .unwrap();
    assert_eq!(cited[0].source_handle, cited[1].source_handle);
    assert_eq!(cited[1].page, "view 27");
    assert_eq!(db.get_number_of_sources(), 1);
    assert_eq!(db.get_number_of_repositories(), 1);
    assert!(build_plan(&db, wording).unwrap().moves.is_empty());
}

/// A page of Loire-Atlantique's present site, its viewer open at the first view of a register.
const DETAIL: &str = "https://archives-numerisees.loire-atlantique.fr/chercher/etat-civil?detail=1001&x--modeRestit=y#visionneuse-manual|/_recherche-api/visionneuse-infos/a/b/c/image/2001/0|0|0";

#[test]
fn parse_link_reads_the_pages_of_an_arkotheque_site() {
    let read = |link: &str| {
        let (site, register, view, _) = view(link);
        (site, register, view)
    };
    let register = || ("ad44".to_owned(), "ad44:detail:1001".to_owned());
    let (site, key) = register();
    assert_eq!(read(DETAIL), (site, key, Some(1)));
    let (site, key) = register();
    let encoded = DETAIL.replace("|0|0", "|0|11").replace('|', "%7C");
    assert_eq!(read(&encoded), (site, key, Some(12)));
    // The register's page, its viewer closed.
    let (site, key) = register();
    assert_eq!(read(DETAIL.split('#').next().unwrap()), (site, key, None));
    // A search page names no register, and the front page no record.
    let page = "https://archives-numerisees.loire-atlantique.fr/";
    let search = format!("{page}chercher/etat-civil");
    assert_eq!(view(&search).1, "ad44:records");
    assert!(parse_link(page).is_none());
}

#[test]
fn parse_link_reads_records_without_a_register() {
    for (url, register, label) in [
        (
            "https://agatha.arch.be/data/acts/ABC_00000001",
            "agatha:records",
            "ABC_00000001",
        ),
        (
            "https://sallevirtuelle.cotesdarmor.fr/EC/ecx/consult.aspx?image=000000000000001",
            "ad22:records",
            "000000000000001",
        ),
    ] {
        let link = parse_link(url).unwrap();
        assert_eq!(link.kind, RegisterKind::Unnamed);
        assert_eq!(link.register, register);
        assert_eq!(link.label.as_deref(), Some(label));
    }
}

#[test]
fn parse_link_reads_an_address_with_its_scheme_twice() {
    let link = parse_link(&format!("https://{ARK_A}")).unwrap();
    assert_eq!(link.url, ARK_A);
    assert_eq!(link.register, "ark:/15049/vta0000000000a1");
}

/// A citation of `source` with this page and a note for each link.
fn citation_with(db: &mut DbGeneric, source: &str, page: &str, links: &[&str]) -> String {
    use saga_calc::tool::normalizesources::link_note;
    let mut trans = db.transaction_begin("setup", false);
    let mut citation = Citation::new();
    citation.source_handle = Some(source.to_owned());
    citation.page = page.to_owned();
    for link in links {
        let note = db
            .add_note(&mut link_note(link, link), &mut trans, true)
            .unwrap();
        citation.note_list.push(note);
    }
    let handle = db.add_citation(&mut citation, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    handle
}

fn titled(db: &mut DbGeneric, title: &str) -> String {
    let mut trans = db.transaction_begin("setup", false);
    let mut source = Source::new();
    source.title = title.to_owned();
    let handle = db.add_source(&mut source, &mut trans, true).unwrap();
    db.transaction_commit(&mut trans).unwrap();
    handle
}

const HOST: &str = "archives-numerisees.loire-atlantique.fr";

/// The citations of a source named after a site go to the register of their own link, and keep what they hold.
#[test]
fn the_citations_of_a_source_named_after_a_site_move_by_their_links() {
    let mut db = DbGeneric::new();
    let source = titled(&mut db, HOST);
    let other = DETAIL.replace("detail=1001", "detail=1002");
    let numbered = citation_with(&mut db, &source, "page 3, acte n° 8", &[DETAIL]);
    let bare = citation_with(&mut db, &source, "", &[DETAIL]);
    let elsewhere = citation_with(&mut db, &source, "", &[&other]);
    let before = db.get_citation_from_handle(&numbered).unwrap();

    let plan = build_plan(&db, Wording::default()).unwrap();
    let summary = plan.summary();
    assert_eq!((summary.repositories_new, summary.sources_new), (1, 2));
    assert_eq!((summary.citations_moved, summary.citations_new), (3, 0));
    assert_eq!((summary.sources_removed, summary.sources_kept), (1, 0));
    assert_eq!((summary.unrecognised, summary.citations_left), (0, 0));

    let applied = apply(&mut db, &plan, TRANSACTION).unwrap();
    assert_eq!((applied.sources, applied.citations_moved), (2, 3));
    assert_eq!(applied.sources_removed, 1);
    let after = db.get_citation_from_handle(&numbered).unwrap();
    assert_eq!(after.page, "page 3, acte n° 8");
    assert_eq!(after.note_list, before.note_list);
    let bare = db.get_citation_from_handle(&bare).unwrap();
    assert_eq!(bare.page, "view 1");
    assert_eq!(bare.source_handle, after.source_handle);
    let elsewhere = db.get_citation_from_handle(&elsewhere).unwrap();
    assert_ne!(elsewhere.source_handle, after.source_handle);
    assert!(db.get_source_from_handle(&source).is_err());
    assert!(build_plan(&db, Wording::default()).unwrap().is_empty());
    assert!(db.undo().unwrap());
    assert_eq!(db.get_citation_from_handle(&numbered).unwrap(), before);
    assert_eq!(db.get_number_of_sources(), 1);
}

/// A citation without a register to go to stays, with its source, and the plan says why.
#[test]
fn the_citations_without_a_register_stay() {
    let mut db = DbGeneric::new();
    let source = titled(&mut db, HOST);
    let other = DETAIL.replace("detail=1001", "detail=1002");
    let moved = citation_with(&mut db, &source, "", &[DETAIL]);
    let stay = [
        citation_with(&mut db, &source, "", &[]),
        citation_with(&mut db, &source, "", &[UNKNOWN]),
        citation_with(&mut db, &source, "", &[DETAIL, &other]),
    ];
    let plan = build_plan(&db, Wording::default()).unwrap();
    let why: Vec<WhyLeft> = plan.left.iter().map(|l| l.why.clone()).collect();
    assert_eq!(
        why,
        vec![
            WhyLeft::NoLink,
            WhyLeft::NotRecognised(UNKNOWN.to_owned()),
            WhyLeft::SeveralRegisters,
        ]
    );
    assert_eq!(plan.summary().sources_kept, 1);
    apply(&mut db, &plan, TRANSACTION).unwrap();
    for handle in &stay {
        let citation = db.get_citation_from_handle(handle).unwrap();
        assert_eq!(citation.source_handle.as_ref(), Some(&source));
    }
    let moved = db.get_citation_from_handle(&moved).unwrap();
    assert_ne!(moved.source_handle.as_ref(), Some(&source));
}

/// A register left out keeps its citations in the source, which then stays.
#[test]
fn a_source_named_after_a_site_stays_while_it_has_citations() {
    let mut db = DbGeneric::new();
    let source = titled(&mut db, HOST);
    let other = DETAIL.replace("detail=1001", "detail=1002");
    citation_with(&mut db, &source, "", &[DETAIL]);
    citation_with(&mut db, &source, "", &[&other]);
    let plan = build_plan(&db, Wording::default()).unwrap();
    let less = plan.without(&["ad44:detail:1002".to_owned()]);
    assert_eq!(less.summary().citations_moved, 1);
    apply(&mut db, &less, TRANSACTION).unwrap();
    assert!(db.get_source_from_handle(&source).is_ok());
}

/// A source the user named is not emptied, whatever links its citations hold.
#[test]
fn a_source_with_a_title_of_its_own_keeps_its_citations() {
    let mut db = DbGeneric::new();
    let source = titled(&mut db, "Parish registers of a village");
    citation_with(&mut db, &source, "", &[DETAIL]);
    assert!(build_plan(&db, Wording::default()).unwrap().is_empty());
}

/// The archives of the other departments come from the table of the registers.
#[test]
fn parse_link_knows_the_archives_of_the_departments() {
    let read = |link: &str| {
        let link = parse_link(link).expect("recognised");
        (link.site.name, link.register, link.view)
    };
    assert_eq!(
        read("https://archives.finistere.fr/ark:/99999/vta0001/daogrp/0/7"),
        (
            "Archives départementales du Finistère",
            "ark:/99999/vta0001".to_owned(),
            Some(7)
        )
    );
    assert_eq!(
        read("https://archives.paris.fr/archives-numerisees/etat-civil?detail=12"),
        ("Archives de Paris", "ad75:detail:12".to_owned(), None)
    );
    // With `www.` as without it.
    assert_eq!(
        read("https://www.archives.yonne.fr/a/record").1,
        "ad89:records"
    );
    // The host of today and the one before it are the same archives.
    for host in ["portail-archives.doubs.fr", "recherche-archives.doubs.fr"] {
        assert_eq!(
            read(&format!("https://{host}/a/record")),
            (
                "Archives départementales du Doubs",
                "ad25:records".to_owned(),
                None
            )
        );
    }
    for (host, register) in [
        ("archives.lamayenne.fr", "ad53:records"),
        ("chercher-archives.lamayenne.fr", "ad53:records"),
        ("www.archivesdepartementales.puy-de-dome.fr", "ad63:records"),
        ("www.archivesdepartementales.puydedome.fr", "ad63:records"),
        ("archives.minisite.ariege.inovawork.net", "ad09:records"),
        ("www.loire.fr", "ad42:records"),
        ("consultation.archives-loiret.fr", "ad45:records"),
        ("www.archives49.fr", "ad49:records"),
        ("archivesenligne.archives.cg54.fr", "ad54:records"),
        ("archivesenligne.meurthe-et-moselle.fr", "ad54:records"),
        ("archives.bas-rhin.fr", "ad67:records"),
        ("www.archives82.fr", "ad82:records"),
    ] {
        assert_eq!(read(&format!("https://{host}/a/record")).1, register);
    }
    // One host for two departments, or for the archives of several: not guessed.
    assert!(parse_link("https://archives-deux-sevres-vienne.fr/a/record").is_none());
    assert!(parse_link("http://archinoe.net/v2/ad17/a/record").is_none());
}

/// What Saga may ask a site for is not known for the archives of the table: no image is asked of them.
#[test]
fn the_archives_of_the_table_are_asked_nothing() {
    use saga_calc::tool::normalizesources::site_of;
    use saga_calc::tool::recordimage::image_request;
    let link = "https://archives.finistere.fr/ark:/99999/vta0001/daogrp/0/7";
    assert!(site_of(link).is_none());
    assert!(image_request(link).is_none());
}
