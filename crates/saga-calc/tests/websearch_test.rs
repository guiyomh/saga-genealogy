//! Searches on other websites (`saga_calc::websearch`), on synthetic trees: no network.

use saga_calc::websearch::registers::{all, of_place, table};
use saga_calc::websearch::store::Store;
use saga_calc::websearch::{
    BadAddress, Field, Query, Scope, check, fill, read_sites, saga_sites, searchable, subjects,
    write_sites,
};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_model::AttributeType;
use saga_model::attribute::Attribute;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;

fn query(scope: Scope) -> Query {
    Query {
        scope,
        surname: "Moreau".into(),
        given: "Élise Anne".into(),
        place: "Laon".into(),
        from: "1828".into(),
        to: "1899".into(),
        ..Query::default()
    }
}

fn url(template: &str, query: &Query) -> Option<String> {
    fill(template, query).map(|link| link.url)
}

#[test]
fn test_fill_encodes_the_values() {
    let link = fill(
        "https://a.org/?n=%(surname)s&g=%(given)s",
        &query(Scope::Life),
    )
    .unwrap();
    assert_eq!(link.url, "https://a.org/?n=Moreau&g=%C3%89lise%20Anne");
    assert_eq!(link.sent, [Field::Surname, Field::Given]);
    // A name cannot add a parameter of its own.
    let sly = Query {
        surname: "a&b=c#d".into(),
        ..Query::default()
    };
    assert_eq!(
        url("https://a.org/?n=%(surname)s", &sly).unwrap(),
        "https://a.org/?n=a%26b%3Dc%23d"
    );
}

#[test]
fn test_an_empty_field_is_not_sent() {
    let template = "https://a.org/s?go=1&n=%(surname)s&p=%(place)s&y=%(year_from)s";
    let mut q = query(Scope::Life);
    q.place = "  ".into();
    let link = fill(template, &q).unwrap();
    assert_eq!(link.url, "https://a.org/s?go=1&n=Moreau&y=1828");
    assert_eq!(link.sent, [Field::Surname, Field::From]);
    // Nothing to send: no link, rather than the front page of the site.
    assert_eq!(fill(template, &Query::default()), None);
    // A key in the path cannot be left out.
    assert_eq!(url("https://a.org/%(place)s?n=%(surname)s", &q), None);
    // The sign that joined an empty name goes too.
    q.given.clear();
    assert_eq!(
        url(
            "https://a.org/#q=\"%(surname)s\"&all=%(surname)s+%(given)s",
            &q
        )
        .unwrap(),
        "https://a.org/#q=%22Moreau%22&all=Moreau"
    );
}

/// Gallica blocks a search opened from elsewhere, even at the address its own page gives: its front page is opened, and the name is copied.
#[test]
fn test_gallica_is_opened_on_its_front_page() {
    let sites = saga_sites();
    let gallica = sites.iter().find(|site| site.name == "Gallica").unwrap();
    let mut q = query(Scope::Life);
    let link = gallica.link(&q).unwrap();
    assert_eq!(link.url, "https://gallica.bnf.fr/");
    assert_eq!(link.sent, []);
    assert_eq!(q.full_name(), "Élise Anne Moreau");
    // One name alone has no space where the other would be.
    q.given.clear();
    assert_eq!(q.full_name(), "Moreau");
}

/// Retronews hides its search in a code: percent-encoded JSON, in Base64. The code below, for "Élise Anne Moreau", was opened on the site, which filled its field in and searched.
#[test]
fn test_retronews_is_searched_by_its_code() {
    let sites = saga_sites();
    let site = sites.iter().find(|site| site.name == "Retronews").unwrap();
    assert_eq!(site.takes(), [Field::Surname, Field::Given]);
    let link = site.link(&query(Scope::Life)).unwrap();
    assert_eq!(link.sent, [Field::Surname, Field::Given]);
    assert_eq!(
        link.url,
        "https://www.retronews.fr/search?page=1&q=JTdCJTIyc2VhcmNoJTIyJTNBJTdCJTIydHlwZSUyMiUzQSUyMnNpbXBsZSUyMiUyQyUyMmNyaXRlcmlhJTIyJTNBJTdCJTIyc2VhcmNoVGV4dCUyMiUzQSUyMiVDMyU4OWxpc2UlMjBBbm5lJTIwTW9yZWF1JTIyJTdEJTJDJTIycGFnZSUyMiUzQTAlMkMlMjJzb3J0JTIyJTNBJTIycmVsZXZhbmNlJTIyJTdEJTJDJTIyc29ydCUyMiUzQSUyMnJlbGV2YW5jZSUyMiU3RA%3D%3D"
    );
    assert_eq!(site.link(&Query::default()), None);
}

/// The first given name, the department and two years around the event: the user saw these searches find records for a birth, a marriage and a death (2026-12-29).
#[test]
fn test_familysearch_is_searched_by_name() {
    let sites = saga_sites();
    let site = sites.iter().find(|s| s.name == "FamilySearch").unwrap();
    let mut q = query(Scope::Life);
    q.department = "Aisne, France".into();
    q.language = "fr".into();
    let page = "https://www.familysearch.org/fr/search/record/results?q.surname=Moreau&q.givenName=%C3%89lise";
    let of = |q: &Query| site.link(q).unwrap().url;
    let event = |kind: &str, from: i64, to: i64| {
        format!(
            "{page}&q.{kind}LikePlace=Aisne%2C%20France&q.{kind}LikeDate.from={from}&q.{kind}LikeDate.to={to}"
        )
    };
    // The whole life is searched by the birth, not up to the death.
    assert_eq!(of(&q), event("birth", 1826, 1830));
    assert_eq!(
        site.link(&q).unwrap().sent,
        [
            Field::Surname,
            Field::FirstGiven,
            Field::Department,
            Field::AroundFrom,
            Field::AroundTo
        ]
    );
    // "About 1828": the birth has a span.
    q.birth_to = "1838".into();
    assert_eq!(of(&q), event("birth", 1826, 1840));
    q.scope = Scope::Marriage;
    q.to = "1829".into();
    assert_eq!(of(&q), event("marriage", 1826, 1831));
    q.scope = Scope::Death;
    assert_eq!(of(&q), event("death", 1826, 1831));
    // Another event has no parameter of its own.
    q.scope = Scope::Other;
    assert_eq!(of(&q), page);
    // Not a year, or nothing: not sent.
    q.scope = Scope::Birth;
    q.department.clear();
    q.from = "about".into();
    q.to.clear();
    assert_eq!(of(&q), page);
}

/// The parameters of a search the user made on the site: the department and the years of the event, and not the empty ones (2026-12-29).
#[test]
fn test_geneanet_is_searched_by_department_and_period() {
    let sites = saga_sites();
    let site = sites.iter().find(|s| s.name == "Geneanet").unwrap();
    let mut q = Query {
        surname: "Moreau".into(),
        given: "Louis Marie".into(),
        place: "Varades".into(),
        department: "Loire-Atlantique, France".into(),
        from: "1765".into(),
        to: "1820".into(),
        ..Query::default()
    };
    let of = |q: &Query| site.link(q).unwrap().url;
    let page = "https://www.geneanet.org/fonds/individus/?go=1&nom=Moreau&prenom=Louis";
    let zone = "&zonegeo__0__=Loire-Atlantique%2C%20France&country__0__=FRA&subregion__0__=F44";
    // The whole life is searched by the birth, not up to the death.
    assert_eq!(
        of(&q),
        format!("{page}{zone}&type_periode=birth_between&from=1763&to=1767")
    );
    assert_eq!(
        site.link(&q).unwrap().sent,
        [
            Field::Surname,
            Field::FirstGiven,
            Field::Department,
            Field::AroundFrom,
            Field::AroundTo
        ]
    );
    // Another event is looked for among all the dates.
    for (scope, period) in [
        (Scope::Marriage, "wedding_between"),
        (Scope::Death, "death_between"),
        (Scope::Other, "between"),
    ] {
        q.scope = scope;
        assert_eq!(
            of(&q),
            format!("{page}{zone}&type_periode={period}&from=1763&to=1822")
        );
    }
    // No years: no period.
    q.from.clear();
    q.to.clear();
    assert_eq!(of(&q), format!("{page}{zone}"));
    // A department whose number on the site is not known, and a place outside France: the commune.
    for department in ["Corse-du-Sud, France", "Martinique, France", ""] {
        q.department = department.into();
        assert_eq!(of(&q), format!("{page}&place__0__=Varades"), "{department}");
        assert_eq!(
            site.link(&q).unwrap().sent,
            [Field::Surname, Field::Place, Field::FirstGiven]
        );
    }
    // The period alone is not a search.
    assert_eq!(site.link(&Query::default()), None);
}

/// What the tree tells of a place or of a birth is not sent for the one typed instead.
#[test]
fn test_an_edited_search_forgets_what_it_replaces() {
    let known = Query {
        department: "Aisne, France".into(),
        birth_to: "1838".into(),
        ..query(Scope::Life)
    };
    let edited = |place: &str, from: &str| {
        known.edited(
            "Moreau".into(),
            "Élise".into(),
            place.into(),
            from.into(),
            "1899".into(),
        )
    };
    let same = edited("Laon", "1828");
    assert_eq!(same.field(Field::Department), "Aisne, France");
    assert_eq!(same.field(Field::AroundTo), "1840");
    for place in ["", "Rouen"] {
        assert_eq!(
            edited(place, "1828").field(Field::Department),
            "",
            "{place}"
        );
    }
    assert_eq!(edited("Laon", "1850").field(Field::AroundTo), "1852");
    assert_eq!(edited("Laon", "").field(Field::AroundTo), "");
}

#[test]
fn test_the_years_follow_the_scope() {
    let template =
        "https://a.org/?n=%(surname)s&b=%(birth_year)s&m=%(marriage_year)s&d=%(death_year)s";
    let of = |scope| url(template, &query(scope)).unwrap();
    assert_eq!(of(Scope::Life), "https://a.org/?n=Moreau&b=1828&d=1899");
    assert_eq!(of(Scope::Birth), "https://a.org/?n=Moreau&b=1828");
    assert_eq!(of(Scope::Marriage), "https://a.org/?n=Moreau&m=1828");
    assert_eq!(of(Scope::Death), "https://a.org/?n=Moreau&d=1899");
    assert_eq!(of(Scope::Other), "https://a.org/?n=Moreau");
}

#[test]
fn test_addresses_that_cannot_be_used() {
    for bad in [
        "ftp://a.org",
        "javascript:alert(1)",
        "https://",
        "https://%(surname)s.org/",
        "https://me@a.org/",
        "a.org",
    ] {
        assert_eq!(check(bad), Err(BadAddress::NotWeb), "{bad}");
    }
    assert_eq!(
        check("https://a.org/?x=%(shoe_size)s"),
        Err(BadAddress::UnknownKey("shoe_size".into()))
    );
    assert_eq!(check("https://a.org/?x=%(birth_year)s"), Ok(()));
}

#[test]
fn test_saga_sites_are_all_usable() {
    let list = read_sites(include_str!("../src/websearch/sites.csv"), false);
    assert_eq!(list.left_out, 0);
    let full = Query {
        familysearch: "ABCD-123".into(),
        language: "en".into(),
        ..query(Scope::Life)
    };
    for site in &list.sites {
        assert!(site.url.starts_with("https://"), "{}", site.name);
        let link = site.link(&full).unwrap();
        assert!(!link.url.contains("%("), "{}", link.url);
        // A site that receives nothing says why.
        assert!(!link.sent.is_empty() || !site.comment.is_empty());
    }
    let filae = list.sites.iter().find(|s| s.name == "Filae").unwrap();
    assert_eq!(
        filae.link(&full).unwrap().url,
        "https://www.filae.com/search?ln=Moreau&fn=%C3%89lise%20Anne&sy=1828&ey=1899"
    );
    let page = &list.sites[0];
    assert_eq!(page.takes(), [Field::FamilySearch]);
    assert_eq!(page.link(&query(Scope::Life)), None);
}

#[test]
fn test_websearch_lists_are_read() {
    let text = "\u{feff}Navigation type,Title,Is enabled,URL,Comment\r\n\
        \"People, Families\",\"One, \"\"two\"\"\",1,https://a.org/?n=%(surname)s,Hello\r\n\
        People,Off,0,https://b.org/?n=%(surname)s,\r\n\
        Sources,Books,1,https://c.org/?t=%(source_title)s,\r\n\
        People,Odd,1,https://d.org/?t=%(unknown)s,\r\n\
        *,Off,1,https://e.org/,\r\n";
    let list = read_sites(text, true);
    assert_eq!(list.left_out, 2);
    let names: Vec<&str> = list.sites.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["One, \"two\"", "Off", "Off (2)"]);
    assert!(!list.sites[1].enabled);
    assert_eq!(
        read_sites(&write_sites(&list.sites), true).sites,
        list.sites
    );
}

#[test]
fn test_store_keeps_the_user_sites_apart() {
    let dir = std::env::temp_dir().join(format!("saga-websearch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut store = Store::open(&dir).unwrap();
    assert_eq!(store.sites, saga_sites());
    store.set_enabled("Gallica", false).unwrap();
    store.set_registers(false).unwrap();
    let kept = store
        .save_site(None, "Filae", "https://mine.org/?n=%(surname)s")
        .unwrap();
    assert_eq!(kept, "Filae (2)");
    store.set_opened("I0001", "Filae", "2026-12-27").unwrap();
    let (added, left_out) = store
        .import("People,Again,1,https://mine.org/?n=%(surname)s,\nPeople,New,1,https://n.org/?n=%(surname)s,\n")
        .unwrap();
    assert_eq!((added, left_out), (1, 1));

    let mut again = Store::open(&dir).unwrap();
    assert_eq!(again, store);
    assert_eq!(again.opened("I0001", "Filae"), Some("2026-12-27"));
    assert_eq!(again.opened("I0002", "Filae"), None);
    let mine = std::fs::read_to_string(dir.join("sites.csv")).unwrap();
    assert!(!mine.contains("filae.com"), "{mine}");

    // One of Saga's cannot be removed; the user's can be changed, then removed.
    again.remove("Filae").unwrap();
    assert!(again.sites.iter().any(|s| s.name == "Filae"));
    assert_eq!(
        again
            .save_site(Some("Filae (2)"), "Mine", "https://mine.org/")
            .unwrap(),
        "Mine"
    );
    again.remove("Mine").unwrap();
    assert_eq!(again.sites.iter().filter(|s| s.mine).count(), 1);
    // A file that cannot be read is not written over.
    std::fs::write(dir.join("state.json"), "{").unwrap();
    assert!(Store::open(&dir).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An address of the user replaces Saga's, survives the changes of the other page, and goes away; Saga's own is not kept, so that an update still corrects it.
#[test]
fn test_the_user_replaces_the_address_of_registers() {
    let dir = std::env::temp_dir().join(format!("saga-registers-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let aisne = all().find(|r| r.code == "02").unwrap();
    let mut store = Store::open(&dir).unwrap();
    let mut other = Store::open(&dir).unwrap();
    let mine = "https://mine.org/?c=%(place)s&k=%(register_kind)s&y=%(year_from)s";
    store.set_address("02", Some(mine)).unwrap();
    other.reload().unwrap();
    other.set_enabled("Gallica", false).unwrap();
    let again = Store::open(&dir).unwrap();
    let registers = again.registers_of(aisne);
    assert_eq!(
        (registers.url.as_str(), &registers.archives),
        (mine, &aisne.archives)
    );
    assert_eq!(
        registers.link(&query(Scope::Birth)).url,
        "https://mine.org/?c=Laon&k=Bapteme&k=Naissance&y=1828"
    );
    let allier = all().find(|r| r.code == "03").unwrap();
    assert_eq!(&again.registers_of(allier), allier);

    store.set_address("02", None).unwrap();
    assert_eq!(&store.registers_of(aisne), aisne);
    store.set_address("02", Some(&aisne.url)).unwrap();
    let state = std::fs::read_to_string(dir.join("state.json")).unwrap();
    assert!(!state.contains("aisne"), "{state}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_departments_are_found_by_name_or_number() {
    let found = |words: &str| -> Vec<&str> {
        all()
            .filter(|r| r.matches(words))
            .map(|r| r.code.as_str())
            .collect()
    };
    assert_eq!(found("").len(), 102);
    assert_eq!(found("44"), ["44"]);
    assert_eq!(found("2a"), ["2A"]);
    assert_eq!(found("vendee"), ["85"]);
    assert_eq!(found("Seine-Inférieure"), ["76"]);
    assert_eq!(found("Laon"), [""; 0]);
}

fn place(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    name: &str,
    kind: i32,
    inside: Option<&str>,
) -> String {
    let mut place = Place::new();
    place.name = PlaceName {
        value: name.to_owned(),
        ..PlaceName::new()
    };
    place.place_type = PlaceType::from_value(kind);
    if let Some(parent) = inside {
        place.placeref_list.push(PlaceRef {
            r#ref: Some(parent.to_owned()),
            ..PlaceRef::new()
        });
    }
    db.add_place(&mut place, trans, true).unwrap()
}

#[test]
fn test_every_department_has_its_registers() {
    assert_eq!(table().len(), 101);
    for registers in table() {
        assert_eq!(check(&registers.url), Ok(()), "{}", registers.name);
    }
}

/// The addresses of FranceArchives' map that no longer led to the registers are replaced by those of the sites of today (2026-12-30).
#[test]
fn test_the_registers_that_moved_have_their_new_address() {
    let url = |code: &str| {
        let registers = table().iter().find(|r| r.code == code).unwrap();
        registers.link(&query(Scope::Birth)).url
    };
    for (code, address) in [
        (
            "09",
            "https://archives.ariege.fr/rechercher-et-consulter/archives-en-ligne/etat-civil/",
        ),
        (
            "42",
            "https://archives.loire.fr/archive/recherche/etatcivil/n:92",
        ),
        (
            "47",
            "https://lotetgaronne.archives.prismia.fr/Recherche/recherchePersonne",
        ),
        (
            "60",
            "https://ressources.archives.oise.fr/v2/ad60/registre.html",
        ),
        (
            "67",
            "https://archives67.alsace.eu/archive/recherche/etatcivil/n:128",
        ),
    ] {
        assert_eq!(url(code), address);
    }
}

/// The site filled its fields in and found the register at the addresses below, for Varades in 1900 (a former commune, kept under Loireauxence) and for Bouaye in 1937 (2026-12-28).
#[test]
fn test_the_registers_of_loire_atlantique_are_searched() {
    let registers = table().iter().find(|r| r.code == "44").unwrap();
    let mut q = query(Scope::Death);
    q.place = "Varades".into();
    q.from = "1900".into();
    q.to = "1900".into();
    let link = registers.link(&q);
    assert_eq!(
        link.sent,
        [Field::Place, Field::From, Field::To, Field::RegisterKind]
    );
    let page = "https://archives-numerisees.loire-atlantique.fr/chercher/etat-civil-et-registres-paroissiaux";
    assert!(link.url.starts_with(&format!("{page}?")));
    // Asked twice: among today's communes and among the former ones.
    for value in [
        "Varades",
        "S%C3%A9pultures%20et%20d%C3%A9c%C3%A8s",
        "1900%7C1900",
    ] {
        assert_eq!(
            link.url.matches(&format!("%5Bq%5D%5B%5D={value}&")).count(),
            2,
            "{value}"
        );
    }
    // The name of the person is not sent, and the whole life has no kind of register.
    assert!(!link.url.contains("Moreau"));
    q.scope = Scope::Life;
    assert!(!registers.link(&q).sent.contains(&Field::RegisterKind));
    // Without criteria, the page of the search.
    let bare = registers.link(&Query::default());
    assert_eq!((bare.url.as_str(), bare.sent.len()), (page, 0));
    // The archives whose search is not known receive nothing.
    let ain = table().iter().find(|r| r.code == "01").unwrap();
    let link = ain.link(&q);
    assert_eq!((link.url, link.sent), (ain.url.clone(), Vec::new()));
}

/// The link of the archives of a department for a birth of 1850, decoded.
fn birth_at(code: &str, place: &str) -> String {
    let registers = table().iter().find(|r| r.code == code).unwrap();
    let query = Query {
        place: place.into(),
        from: "1850".into(),
        to: "1850".into(),
        ..query(Scope::Birth)
    };
    percent_decoded(&registers.link(&query).url)
}

fn percent_decoded(url: &str) -> String {
    let mut bytes = Vec::new();
    let mut rest = url.as_bytes();
    while let [first, tail @ ..] = rest {
        if *first == b'%' {
            let code = std::str::from_utf8(&tail[..2]).unwrap();
            bytes.push(u8::from_str_radix(code, 16).unwrap());
            rest = &tail[2..];
        } else {
            bytes.push(*first);
            rest = tail;
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// Each site found the register with these values, in a browser (2026-12-29). Their lists are compared letter by letter.
#[test]
fn test_the_registers_are_searched_in_the_words_of_each_site() {
    let both = ["Baptêmes", "Naissances"].as_slice();
    let one = ["Baptême", "Naissance"].as_slice();
    for (code, place, commune, kinds) in [
        (
            "14",
            "Amayé-sur-Orne",
            "Amayé-sur-Orne (Calvados, France)",
            both,
        ),
        ("19", "Allassac", "Allassac (Corrèze, France)", both),
        ("25", "Le Bélieu", "Bélieu (Le)", &[]),
        (
            "26",
            "Barbières",
            "Barbières (Drôme, France)",
            &["BAPTEME", "NAISSANCE"],
        ),
        ("27", "Amécourt", "Amécourt (Eure, France)", both),
        (
            "37",
            "Athée-sur-Cher",
            "Athée-sur-Cher (Indre-et-Loire, France)",
            both,
        ),
        (
            "51",
            "Le Baizil",
            "Baizil (Le) (Marne, France)",
            &["baptêmes - naissances"],
        ),
        ("55", "Les Éparges", "EPARGES (LES)", both),
        ("58", "Avrée", "AVRÉE", &[]),
        ("59", "Saint-Amand-les-Eaux", "SAINT-AMAND-LES-EAUX", both),
        (
            "68",
            "Algolsheim",
            "Algolsheim",
            &["Registre de baptêmes", "Registre de naissances"],
        ),
        ("69", "L’Arbresle", "L'ARBRESLE", one),
        (
            "73",
            "Aiguebelette-le-Lac",
            "Aiguebelette-le-Lac (Savoie, France)",
            one,
        ),
        (
            "80",
            "Acheux-en-Amiénois",
            "Acheux-en-Amiénois (Somme, France)",
            &["Baptêmes, naissances"],
        ),
        (
            "90",
            "Argiésans",
            "Argiésans (Territoire de Belfort, France)",
            &["Naissance"],
        ),
        ("91", "Abbeville-la-Rivière", "ABBEVILLE-LA-RIVIERE", &[]),
        ("972", "Basse-Pointe", "Basse-Pointe", &[]),
    ] {
        let url = birth_at(code, place);
        let values = |end: &str| -> Vec<String> {
            url.split(['?', '&'])
                .filter_map(|parameter| parameter.split_once('='))
                .filter(|(name, _)| name.ends_with(end))
                .map(|(_, value)| value.to_owned())
                .collect()
        };
        assert_eq!(values("GeographicName[]"), [commune], "{code}");
        let asked = [values("PhysicalCharacteristic[]"), values("Subject[]")].concat();
        assert_eq!(asked, kinds, "{code}");
        // The archives of the Doubs do not ask for the years.
        assert_eq!(url.contains("=1850"), code != "25", "{code}");
    }
    // The user gave the search of the Aisne; the site takes the commune without its number.
    assert_eq!(
        birth_at("02", "Achery"),
        "https://archives.aisne.fr/archive/resultats/etatcivil/n:11?type=etatcivil&RECH_commune=Achery&RECH_dates_debut=1850&RECH_dates_fin=1850&RECH_acte[]=Bapteme&RECH_acte[]=Naissance"
    );
    let dordogne = birth_at("24", "Abjat-sur-Bandiat");
    assert!(dordogne.contains("[q][]=Abjat-sur-Bandiat&"));
    assert!(dordogne.contains("[q][]=1850|1850&"));
}

/// The archives of the Seine-Maritime ask for the register and the record by name and by code. The user gave a search of births (2027-01-01), and others with years (2027-01-02).
#[test]
fn test_the_registers_of_seine_maritime_are_searched() {
    let registers = table().iter().find(|r| r.code == "76").unwrap();
    let link = |scope, from: &str, to: &str| {
        registers.link(&Query {
            place: "Pommeréval".into(),
            from: from.into(),
            to: to.into(),
            ..query(scope)
        })
    };
    let birth = link(Scope::Birth, "1850", "1850");
    let page = "https://www.archivesdepartementales76.net/archive/resultats/etatcivil/n:113?type=etatcivil";
    assert_eq!(
        percent_decoded(&birth.url),
        format!(
            "{page}&RECH_commune=Pommeréval&RECH_typo_Libel=Registre d'état civil|&RECH_typo_Md5=dff274678e8230b73c3f1c92b86f7ad3|&RECH_act_Libel=Naissances|&RECH_act_Md5=8ed9508580fa441ccb3d81fac588c139|&RECH_unitdate_exacte=1850&arcfacfull=RECH_S"
        )
    );
    assert_eq!(
        birth.sent,
        [Field::Place, Field::From, Field::To, Field::RegisterKind]
    );
    // The user reads the words really sent.
    assert_eq!(birth.kinds, ["Registre d'état civil", "Naissances"]);
    // The site finds "Tréport", not "Le Tréport".
    for (place, sent) in [
        ("Le Tréport", "Tréport"),
        ("Les Grandes-Ventes", "Grandes-Ventes"),
        ("Lestanville", "Lestanville"),
    ] {
        let url = birth_at("76", place);
        assert!(url.contains(&format!("&RECH_commune={sent}&")), "{url}");
    }
    // One year is asked for exactly, several as a range, as in the searches of the user.
    for (from, to, years) in [
        ("1755", "1755", "RECH_unitdate_exacte=1755"),
        (
            "1750",
            "1760",
            "RECH_unitdate_debut=1750&RECH_unitdate_fin=1760",
        ),
        ("1750", "", "RECH_unitdate_debut=1750"),
        ("", "1760", "RECH_unitdate_fin=1760"),
    ] {
        let url = link(Scope::Birth, from, to).url;
        let sent: Vec<&str> = url.split('&').filter(|p| p.contains("unitdate")).collect();
        assert_eq!(sent.join("&"), years);
    }
    // An address of the user may have the codes alone: the names are still read.
    let mine = registers.at("https://mine.org/?c=%(SeineMaritime.record_code)s");
    assert_eq!(mine.link(&query(Scope::Marriage)).kinds, ["Mariages"]);
    // The years choose the register; on both sides of 1792, or without years, it may be either.
    let (parish, civil) = ("Registre paroissial|", "Registre d'état civil|");
    for (scope, from, to, register, record) in [
        (
            Scope::Birth,
            "1750",
            "1750",
            Some(parish),
            Some("Baptêmes|"),
        ),
        (Scope::Death, "", "1791", Some(parish), Some("Sépultures|")),
        (Scope::Death, "1793", "", Some(civil), Some("Décès|")),
        (
            Scope::Marriage,
            "1850",
            "1850",
            Some(civil),
            Some("Mariages|"),
        ),
        (Scope::Marriage, "1790", "1795", None, Some("Mariages|")),
        (Scope::Birth, "1792", "1792", None, None),
        (Scope::Birth, "", "", None, None),
        // One end left empty: the record may be in the other registers.
        (Scope::Birth, "", "1850", None, None),
        (Scope::Birth, "1780", "", None, None),
        (Scope::Life, "1850", "1899", None, None),
    ] {
        let url = percent_decoded(&link(scope, from, to).url);
        let value = |name: &str| {
            url.split('&')
                .find_map(|parameter| parameter.strip_prefix(name)?.strip_prefix('='))
        };
        let case = format!("{scope:?} {from}-{to}");
        assert_eq!(value("RECH_typo_Libel"), register, "{case}");
        assert_eq!(value("RECH_act_Libel"), record, "{case}");
        assert_eq!(value("RECH_typo_Md5").is_some(), register.is_some());
        assert_eq!(value("RECH_act_Md5").is_some(), record.is_some());
    }
    // Without a commune nor an event, the page opens as before.
    assert_eq!(registers.link(&Query::default()).url, page);
}

/// A search without criteria opens the empty form: the page of results needs some.
#[test]
fn test_the_registers_open_on_their_form_without_criteria() {
    let nord = table().iter().find(|r| r.code == "59").unwrap();
    let form = "https://archivesdepartementales.lenord.fr/search/form/dc4e871d-0b62-41fb-9921-5ded573781b8";
    assert_eq!(nord.link(&Query::default()).url, form);
    // The whole life has no kind of record.
    let link = nord.link(&query(Scope::Life));
    assert_eq!(link.sent, [Field::Place, Field::From, Field::To]);
    // An address of the user keeps the words of the site, and has its own page.
    let mine = nord.at("https://mine.org/r?c=%(place_capitals)s&k=%(register_kind)s");
    assert_eq!(
        mine.link(&query(Scope::Death)).url,
        "https://mine.org/r?c=LAON&k=S%C3%A9pultures&k=D%C3%A9c%C3%A8s"
    );
    assert_eq!(mine.link(&Query::default()).url, "https://mine.org/r");
}

#[test]
fn test_registers_of_flat_places() {
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    for (title, commune, code) in [
        ("Laon, 02408, Aisne, Picardie, France", "Laon", Some("02")),
        ("Laon, Aisne", "Laon", Some("02")),
        ("Rouen, Seine-Inférieure, France", "Rouen", Some("76")),
        ("Paris, France", "Paris", Some("75")),
        ("Paris", "Paris", Some("75")),
        ("Vienne", "Vienne", None),
        ("Liège, Province de Liège, Belgique", "Liège", Some("BE")),
        // Names of departments, in other countries.
        ("Porrentruy, Jura, Suisse", "Porrentruy", None),
        ("Vienne, Autriche", "Vienne", None),
        ("Sainte-Croix", "Sainte-Croix", None),
    ] {
        let handle = place(&mut db, &mut trans, title, PlaceType::UNKNOWN, None);
        let found = of_place(&db, &handle).unwrap();
        assert_eq!(found.commune, commune, "{title}");
        assert_eq!(found.registers.map(|r| r.code.as_str()), code, "{title}");
    }
    assert_eq!(of_place(&db, "").unwrap().commune, "");
}

/// Élise: born at a hamlet of Laon in 1828, married about 1859, dead in 1899 at Rouen, with a census and a number of FamilySearch. Then a child of today.
fn tree() -> (DbGeneric, String, String, String) {
    let mut db = DbGeneric::new();
    let mut trans = db.transaction_begin("setup", false);
    let t = &mut trans;
    let france = place(&mut db, t, "France", PlaceType::COUNTRY, None);
    let aisne = place(&mut db, t, "Aisne", PlaceType::DEPARTMENT, Some(&france));
    let laon = place(&mut db, t, "Laon", PlaceType::CITY, Some(&aisne));
    let hamlet = place(&mut db, t, "Semilly", PlaceType::HAMLET, Some(&laon));
    let rouen = place(
        &mut db,
        t,
        "Rouen, Seine-Maritime, France",
        PlaceType::UNKNOWN,
        None,
    );
    let mut event = |db: &mut DbGeneric, kind: i32, year: i64, place: &str| {
        let mut event = Event::new();
        event.r#type = EventType::from_value(kind);
        event.date.set_yr_mon_day(year, 0, 0, None).unwrap();
        event.place = place.to_owned();
        let handle = db.add_event(&mut event, t, true).unwrap();
        EventRef {
            r#ref: Some(handle),
            ..EventRef::new()
        }
    };
    let birth = event(&mut db, EventType::BIRTH, 1828, &hamlet);
    let census = event(&mut db, EventType::CENSUS, 1872, &laon);
    let death = event(&mut db, EventType::DEATH, 1899, &rouen);
    let marriage = event(&mut db, EventType::MARRIAGE, 1859, "");
    let born_now = event(&mut db, EventType::BIRTH, 2015, &laon);
    let census_handle = census.r#ref.clone().unwrap();

    let mut elise = Person::new();
    elise.primary_name.first_name = "Élise Anne".to_owned();
    elise.primary_name.surname_list = vec![Surname {
        surname: "Moreau".to_owned(),
        ..Surname::new()
    }];
    elise.event_ref_list = vec![birth, census, death];
    elise.birth_ref_index = 0;
    elise.death_ref_index = 2;
    let mut number = Attribute::new();
    number.r#type = AttributeType::from_xml_str("_FSFTID");
    number.value = "ABCD-123".to_owned();
    elise.attribute_list.push(number);
    let elise = db.add_person(&mut elise, t, true).unwrap();
    let mut family = Family::new();
    family.mother_handle = Some(elise.clone());
    family.event_ref_list = vec![marriage];
    let family = db.add_family(&mut family, t, true).unwrap();
    let mut person = db.get_person_from_handle(&elise).unwrap();
    person.family_list.push(family);
    db.commit_person(&mut person, t, None);

    let mut child = Person::new();
    child.event_ref_list = vec![born_now];
    child.birth_ref_index = 0;
    let child = db.add_person(&mut child, t, true).unwrap();
    (db, elise, child, census_handle)
}

#[test]
fn test_subjects_of_a_person() {
    let (db, elise, _, census) = tree();
    let elise = db.get_person_from_handle(&elise).unwrap();
    let all = subjects(&db, &elise, None, "fr").unwrap();
    let seen: Vec<_> = all
        .iter()
        .map(|s| {
            (
                s.query.scope,
                s.query.place.as_str(),
                s.query.from.as_str(),
                s.query.to.as_str(),
                s.registers.map(|r| r.code.as_str()),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (Scope::Life, "Laon", "1828", "1899", Some("02")),
            (Scope::Birth, "Laon", "1828", "1828", Some("02")),
            (Scope::Marriage, "", "1859", "1859", None),
            (Scope::Death, "Rouen", "1899", "1899", Some("76")),
        ]
    );
    let departments: Vec<&str> = all.iter().map(|s| s.query.department.as_str()).collect();
    assert_eq!(
        departments,
        [
            "Aisne, France",
            "Aisne, France",
            "",
            "Seine-Maritime, France"
        ]
    );
    assert_eq!(all[0].query.birth_to, "1828");
    assert_eq!(all[0].query.surname, "Moreau");
    assert_eq!(all[0].query.familysearch, "ABCD-123");
    let asked = subjects(&db, &elise, Some(&census), "fr").unwrap();
    assert_eq!(asked.len(), 5);
    assert_eq!(asked[4].event.as_deref(), Some(census.as_str()));
    assert_eq!(asked[4].query.scope, Scope::Other);
}

#[test]
fn test_the_living_are_not_searched() {
    let (db, elise, child, _) = tree();
    assert!(searchable(&db, &db.get_person_from_handle(&elise).unwrap()));
    assert!(!searchable(
        &db,
        &db.get_person_from_handle(&child).unwrap()
    ));
}
