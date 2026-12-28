//! The versions GitHub lists (`saga_calc::releases`): their order, those left out, the file of each system and the news in each language.

use saga_calc::releases::{Kind, Line, REPOSITORY, ReadError, System, Version, newer, read};
use serde_json::json;

fn version(text: &str) -> Version {
    Version::parse(text).expect(text)
}

fn text(line: &Line) -> String {
    line.spans.iter().map(|span| span.text.as_str()).collect()
}

const NOTES: &str = "_Le texte en français suit l'anglais._\r\n\r\n## What is new\r\n\r\nYour trees are kept.\r\n\r\n- **To do** lists the records to find.\r\n\r\n## Install\r\n\r\nOpen it.\r\n\r\n---\r\n\r\n## Nouveautés\r\n\r\nVos arbres sont gardés.\r\n\r\n### Corrections\r\n\r\n- **À faire** liste les actes, voir le [guide](https://example.org/a) et `sharing.json`.\r\n- Un crochet [seul] reste.\r\n\r\n## Installer\r\n\r\nOuvrez-le.";

#[test]
fn trials_come_before_their_version() {
    let order = [
        "0.3.0",
        "0.4.0-alpha",
        "0.4.0-beta.2",
        "0.4.0-beta.10",
        "0.4.0-rc1",
        "0.4.0-rc2",
        "0.4.0-rc10",
        "0.4.0",
        "0.4.1-1",
    ];
    for pair in order.windows(2) {
        assert!(version(pair[0]) < version(pair[1]), "{pair:?}");
    }
    for text in order {
        assert_eq!(version(text).to_string(), text);
    }
}

#[test]
fn versions_are_numbers() {
    assert_eq!(version("v0.3.0"), version("0.3.0"));
    assert_eq!(version("v0.3.0").to_string(), "0.3.0");
    assert!(version("0.10.0") > version("0.9.9"));
    assert!(version("1.0.0") > version("0.99.0"));
    for other in [
        "",
        "v",
        "0.3",
        "0.3.0.1",
        "0.4.0-",
        "0.4.0-rc..1",
        "0.4.0-rc 1",
        "0.+3.0",
        "0..3",
        "latest",
    ] {
        assert_eq!(Version::parse(other), None, "{other}");
    }
}

#[test]
fn the_newest_comes_first_without_drafts() {
    let answer = json!([
        {"tag_name": "v0.2.0", "draft": false, "prerelease": true, "body": null},
        {"tag_name": "v0.10.0", "draft": false, "prerelease": true},
        {"tag_name": "v0.11.0", "draft": true},
        {"tag_name": "nightly", "draft": false},
        {"tag_name": "v0.3.0", "draft": false},
        {"tag_name": "v0.11.0-rc1", "draft": false, "prerelease": true},
    ]);
    let releases = read(answer.to_string().as_bytes()).unwrap();
    let versions = |releases: &[saga_calc::releases::Release]| {
        releases
            .iter()
            .map(|release| release.version.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        versions(&releases),
        ["0.11.0-rc1", "0.10.0", "0.3.0", "0.2.0"]
    );
    let after = newer(releases.clone(), &version("0.2.0"));
    assert_eq!(versions(&after), ["0.11.0-rc1", "0.10.0", "0.3.0"]);
    assert!(newer(releases, &version("0.11.0")).is_empty());
}

#[test]
fn an_answer_that_is_not_a_list_is_an_error() {
    assert!(matches!(read(b"<html>"), Err(ReadError::Json(_))));
    let refusal = br#"{"message": "API rate limit exceeded"}"#;
    assert!(matches!(read(refusal), Err(ReadError::NotAList)));
}

#[test]
fn each_system_has_its_file() {
    let asset = |name: &str| json!({"name": name, "size": 7, "browser_download_url": format!("{REPOSITORY}releases/download/v0.3.0/{name}")});
    let answer = json!([{"tag_name": "v0.3.0", "assets": [
        asset("SHA256SUMS"),
        {"name": "Saga-0.3.0.dmg", "size": 1, "browser_download_url": "https://example.org/Saga-0.3.0.dmg"},
        asset("Saga-0.3.0-setup.exe"),
        asset("Saga-0.3.0.dmg"),
        asset("saga-genealogy_0.3.0_amd64.deb"),
    ]}]);
    let releases = read(answer.to_string().as_bytes()).unwrap();
    let name = |system| releases[0].package(system).unwrap().name.as_str();
    assert_eq!(name(System::Windows), "Saga-0.3.0-setup.exe");
    assert_eq!(name(System::Linux), "saga-genealogy_0.3.0_amd64.deb");
    // The file of another site is not proposed.
    let mac = releases[0].package(System::Mac).unwrap();
    assert!(mac.url.starts_with(REPOSITORY), "{}", mac.url);
    assert_eq!(mac.size, 7);

    assert_eq!(System::of("macos", "aarch64"), Some(System::Mac));
    assert_eq!(System::of("macos", "x86_64"), None);
    assert_eq!(System::of("windows", "x86_64"), Some(System::Windows));
    assert_eq!(System::of("linux", "x86_64"), Some(System::Linux));
}

#[test]
fn the_news_are_in_the_language_asked() {
    let answer = json!([{"tag_name": "v0.3.0", "body": NOTES}]);
    let release = read(answer.to_string().as_bytes()).unwrap().remove(0);
    let french = release.news(true);
    let texts: Vec<String> = french.iter().map(text).collect();
    assert_eq!(
        texts,
        [
            "Vos arbres sont gardés.",
            "Corrections",
            "À faire liste les actes, voir le guide et sharing.json.",
            "Un crochet [seul] reste.",
        ]
    );
    let kinds: Vec<Kind> = french.iter().map(|line| line.kind).collect();
    assert_eq!(kinds, [Kind::Text, Kind::Heading, Kind::Item, Kind::Item]);
    assert!(french[2].spans[0].strong && !french[2].spans[1].strong);
    let english: Vec<String> = release.news(false).iter().map(text).collect();
    assert_eq!(
        english,
        ["Your trees are kept.", "To do lists the records to find."]
    );
}

#[test]
fn news_in_one_language_serve_both() {
    let answer = json!([{"tag_name": "v0.3.0", "body": "## What is new\n\n- A menu."}, {"tag_name": "v0.2.0"}]);
    let releases = read(answer.to_string().as_bytes()).unwrap();
    assert_eq!(text(&releases[0].news(true)[0]), "A menu.");
    assert!(releases[1].news(true).is_empty());
}
