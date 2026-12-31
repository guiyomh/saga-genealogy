//! What the import of a GeneWeb file writes in words is in the language of the user: the catalogue is chosen once for a process, so this test has its own.

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::TempDir;
use common::imported::import;
use saga_db::DbGeneric;
use saga_model::eventtype::EventType;
use saga_model::sagatype::SagaType;
use saga_usecases::i18n;

const FILE: &str = "\
fam Martin Jean 1850 mj +1880 #nm Durand Rose 1850 k1900
fevt
#sep 1890
#pacs 1885
end fevt

fam Petit Luc 1850 m1900 + Petit Anne 1850 e1900

fam Blanc Marc 1850 s1900 + Blanc Louise

rel Martin Jean
beg
- adop: A A + B B
- reco: A A + B B
- cand: A A + B B
- godp: A A + B B
- fost: A A + B B
end

pevt Martin Jean
#acco
#acqu
#adhe
#awar
#bapl
#chgn
#circ
#conl
#demm
#dist
#dotl
#endl
#exco
#flkl
#fune
#hosp
#illn
#lpas
#mdis
#mobm
#mpro
#slgc
#slgp
#slgs
#vteb
#will
note Premier mot
note second mot
note
note troisième mot
end pevt
";

#[test]
fn the_words_written_in_the_tree_are_french() {
    i18n::init_from(&BTreeMap::from([("LANG".into(), "fr_FR.UTF-8".into())]));
    let dir = TempDir::new("geneweb-french");
    let mut db = DbGeneric::new();
    let report = import(&dir, &mut db, "import.gw", FILE.as_bytes()).unwrap();
    assert!(report.messages.is_empty(), "{:?}", report.messages);

    let events: Vec<_> = db.iter_events().map(Result::unwrap).collect();
    let said: BTreeSet<&str> = events.iter().map(|e| e.description.as_str()).collect();
    let expected = ["", "Assassiné", "Disparu", "Exécuté", "Mort jeune", "Tué"];
    assert_eq!(said, BTreeSet::from(expected));

    let own = events.iter().map(|e| &e.r#type);
    let own = own.filter(|t| t.value() == EventType::CUSTOM);
    let own: BTreeSet<String> = own.map(|t| t.xml_str().to_string()).collect();
    let expected = [
        "Accomplissement",
        "Acquisition",
        "Adhésion",
        "Baptême (SDJ)",
        "Changement de nom",
        "Circoncision",
        "Confirmation (SDJ)",
        "Distinction",
        "Distinction militaire",
        "Dotation (SDJ)",
        "Décoration",
        "Démobilisation militaire",
        "Excommunication",
        "Funérailles",
        "Hospitalisation",
        "Lien familial (SDJ)",
        "Liste de passagers",
        "Maladie",
        "Mobilisation militaire",
        "PACS",
        "Promotion militaire",
        "Scellement au conjoint (SDJ)",
        "Scellement aux parents (SDJ)",
        "Scellement à un enfant (SDJ)",
        "Séparation",
        "Union",
        "Vente de biens",
    ];
    assert_eq!(own, expected.map(str::to_owned).into());

    let people: Vec<_> = db.iter_people().map(Result::unwrap).collect();
    let links = people.iter().flat_map(|p| &p.person_ref_list);
    let links: Vec<&str> = links.map(|link| link.rel.as_str()).collect();
    let expected = [
        "Père adoptif",
        "Mère adoptive",
        "Père par reconnaissance",
        "Mère par reconnaissance",
        "Père possible",
        "Mère possible",
        "Parrain",
        "Marraine",
        "Père nourricier",
        "Mère nourricière",
    ];
    assert_eq!(links, expected);

    let notes: Vec<String> = db.iter_notes().map(|note| note.unwrap().get()).collect();
    assert_eq!(notes, ["Premier mot\nsecond mot\n\ntroisième mot"]);
}
