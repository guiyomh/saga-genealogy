//! Port of gramps/gen/merge/test/merge_ref_test.py
//!
//! Each case of Gramps' test, under its class and method names: import the case's Gramps XML document, merge two objects by Gramps ID as the CliMerge plugin does (the merge query of their class), export to Gramps XML and compare the canonical forms. The cases, their expected documents and what Gramps 6.0.8 gives for each come from `port/tools/oracle/merge_fixture.py` (`merge_ref_oracle.json`), which runs Gramps' test methods with a recorder in place of `do_case`, `do_family_case` and `raw_contains`. Saga's result is compared with Gramps' result, which is the test's expected document in every case but `PersonPersonCheck.test_person_cross` (`port/notes.md`, M6); the four `BirthCheck` cases, which read the ExportRaw plugin's dump, compare the person's birth and death reference indexes.

mod common;

use saga_calc::merge::{
    MergeCitationQuery, MergeError, MergeEventQuery, MergeFamilyQuery, MergeMediaQuery,
    MergeNoteQuery, MergePersonQuery, MergePlaceQuery, MergeRepositoryQuery, MergeSourceQuery,
};
use saga_db::generic::DbGeneric;
use saga_xml::exportxml::XmlWriter;
use saga_xml::importxml::{ImportOptions, import_bytes};
use serde_json::{Value, json};

/// The case `class.test` of the fixture.
fn case(class: &str, test: &str) -> Value {
    thread_local! {
        static FIXTURE: Value = common::fixture("merge_ref_oracle.json");
    }
    FIXTURE.with(|fixture| {
        fixture["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .find(|c| c["class"] == class && c["test"] == test)
            .unwrap_or_else(|| panic!("no case {class}.{test}"))
            .clone()
    })
}

/// What CliMerge does: find the two objects by Gramps ID, in the classes' order, and run the merge query of their class.
fn climerge(
    db: &mut DbGeneric,
    primary: &str,
    secondary: &str,
    father_h: Option<&str>,
    mother_h: Option<&str>,
) -> Result<(), MergeError> {
    macro_rules! get {
        ($get:ident) => {
            match db.$get(primary).expect("read") {
                Some(phoenix) => {
                    Some((phoenix, db.$get(secondary).expect("read").expect("titanic")))
                }
                None => None,
            }
        };
    }
    if let Some((phoenix, titanic)) = get!(get_person_from_gramps_id) {
        MergePersonQuery::new(db, phoenix, titanic)?.execute(true, None)?;
    } else if let Some((phoenix, titanic)) = get!(get_family_from_gramps_id) {
        MergeFamilyQuery::new(
            db,
            phoenix,
            titanic,
            father_h.map(str::to_owned),
            mother_h.map(str::to_owned),
        )?
        .execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_event_from_gramps_id) {
        MergeEventQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_place_from_gramps_id) {
        MergePlaceQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_source_from_gramps_id) {
        MergeSourceQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_citation_from_gramps_id) {
        MergeCitationQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_repository_from_gramps_id) {
        MergeRepositoryQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_media_from_gramps_id) {
        MergeMediaQuery::new(db, phoenix, titanic).execute()?;
    } else if let Some((phoenix, titanic)) = get!(get_note_from_gramps_id) {
        MergeNoteQuery::new(db, phoenix, titanic).execute()?;
    } else {
        panic!("no object {primary}");
    }
    Ok(())
}

/// The canonical form of a Gramps XML document: `[name, [[attribute, value]...], text, [children]]`, without `change` attributes, blank text or the header.
fn canonical(xml: &str) -> Value {
    let mut parser = MiniXml {
        text: xml.as_bytes(),
        pos: 0,
    };
    parser.skip_prolog();
    parser.element()
}

/// Just enough of an XML reader for Gramps XML: elements, attributes, text, the five entities and character references.
struct MiniXml<'a> {
    text: &'a [u8],
    pos: usize,
}

impl MiniXml<'_> {
    fn rest(&self) -> &[u8] {
        &self.text[self.pos..]
    }

    fn skip_prolog(&mut self) {
        loop {
            self.skip_blank();
            if self.rest().starts_with(b"<?") {
                self.skip_past(b"?>");
            } else if self.rest().starts_with(b"<!--") {
                self.skip_past(b"-->");
            } else if self.rest().starts_with(b"<!") {
                self.skip_past(b">");
            } else {
                return;
            }
        }
    }

    fn skip_past(&mut self, end: &[u8]) {
        while !self.rest().starts_with(end) {
            self.pos += 1;
        }
        self.pos += end.len();
    }

    fn skip_blank(&mut self) {
        while self.pos < self.text.len() && self.text[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn name(&mut self) -> String {
        let start = self.pos;
        while !self.text[self.pos].is_ascii_whitespace() && !b"/>=".contains(&self.text[self.pos]) {
            self.pos += 1;
        }
        let name = std::str::from_utf8(&self.text[start..self.pos]).expect("utf-8");
        name.rsplit(':').next().unwrap_or(name).to_owned()
    }

    fn element(&mut self) -> Value {
        assert_eq!(self.text[self.pos], b'<');
        self.pos += 1;
        let name = self.name();
        let mut attrs = Vec::new();
        loop {
            self.skip_blank();
            match self.text[self.pos] {
                b'/' => {
                    self.pos += 2;
                    return json!([name, attrs, null, []]);
                }
                b'>' => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    let key = self.name();
                    self.skip_blank();
                    self.pos += 1; // =
                    self.skip_blank();
                    let quote = self.text[self.pos];
                    self.pos += 1;
                    let start = self.pos;
                    while self.text[self.pos] != quote {
                        self.pos += 1;
                    }
                    let value = unescape(&self.text[start..self.pos]);
                    self.pos += 1;
                    if key != "change" && !key.starts_with("xmlns") {
                        attrs.push(json!([key, value]));
                    }
                }
            }
        }
        let mut text = String::new();
        let mut children = Vec::new();
        loop {
            if self.rest().starts_with(b"</") {
                self.skip_past(b">");
                break;
            } else if self.rest().starts_with(b"<!--") {
                self.skip_past(b"-->");
            } else if self.text[self.pos] == b'<' {
                let child = self.element();
                if child[0] != "header" {
                    children.push(child);
                }
            } else {
                let start = self.pos;
                while self.text[self.pos] != b'<' {
                    self.pos += 1;
                }
                if children.is_empty() {
                    text.push_str(&unescape(&self.text[start..self.pos]));
                }
            }
        }
        let text = if text.trim().is_empty() {
            Value::Null
        } else {
            Value::String(text)
        };
        json!([name, attrs, text, children])
    }
}

fn unescape(raw: &[u8]) -> String {
    let raw = std::str::from_utf8(raw).expect("utf-8");
    let mut out = String::new();
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let semi = rest[amp..].find(';').expect("entity end") + amp;
        let entity = &rest[amp + 1..semi];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                let code = if let Some(hex) = entity.strip_prefix("#x") {
                    u32::from_str_radix(hex, 16)
                } else {
                    entity.trim_start_matches('#').parse()
                };
                out.push(char::from_u32(code.expect("character reference")).expect("character"));
            }
        }
        rest = &rest[semi + 1..];
    }
    out.push_str(rest);
    out
}

/// Run the case `class.test` and compare with Gramps.
fn run(class: &str, test: &str) {
    let case = case(class, test);
    let mut db = DbGeneric::new();
    import_bytes(
        &mut db,
        "input.gramps",
        case["input"].as_str().expect("input").as_bytes(),
        0.0,
        &ImportOptions::default(),
    )
    .expect("import");
    let result = climerge(
        &mut db,
        case["phoenix"].as_str().expect("phoenix"),
        case["titanic"].as_str().expect("titanic"),
        case["father_h"].as_str(),
        case["mother_h"].as_str(),
    );
    let gramps = &case["gramps"];
    if let Some(error) = gramps.get("error") {
        let err = result.expect_err("Gramps raises");
        assert_eq!(error[0], "MergeError", "{class}.{test}");
        assert_eq!(
            err,
            MergeError::Merge(error[1].as_str().expect("message").to_owned())
        );
        let expected = case["error"].as_str().expect("expected error");
        assert!(err.to_string().contains(expected), "{class}.{test}: {err}");
        return;
    }
    result.unwrap_or_else(|err| panic!("{class}.{test}: {err}"));
    if case["kind"] == "raw" {
        let person = db.get_person_from_handle("i0000").expect("person i0000");
        let got = json!({
            "birth_ref_index": person.birth_ref_index,
            "death_ref_index": person.death_ref_index,
        });
        assert_eq!(&got, gramps, "{class}.{test}");
        assert_eq!(got, case["expect"], "{class}.{test}");
        return;
    }
    let xml = XmlWriter::new(&db, 0, false)
        .0
        .write_xml_data()
        .expect("export");
    let got = canonical(&xml);
    assert_eq!(
        &got, &gramps["doc"],
        "{class}.{test}: Saga differs from Gramps"
    );
    if (class, test) != ("PersonPersonCheck", "test_person_cross") {
        assert_eq!(
            got, case["expect"],
            "{class}.{test}: Saga differs from the test's expectation"
        );
    }
}

macro_rules! cases {
    ($($class:ident => $module:ident: [$($test:ident),* $(,)?]),* $(,)?) => {$(
        mod $module {
            $(
                #[test]
                fn $test() {
                    super::run(stringify!($class), stringify!($test));
                }
            )*
        }
    )*};
}

cases! {
    PersonCheck => person_check: [test_citation_merge, test_event_merge, test_media_merge, test_note_merge, test_place_merge, test_repository_merge],
    FamilyCheck => family_check: [test_citation_merge, test_event_merge, test_media_merge, test_note_merge, test_place_merge],
    EventCheck => event_check: [test_citation_merge, test_media_merge, test_note_merge, test_place_merge],
    PlaceCheck => place_check: [test_citation_merge, test_media_merge, test_note_merge],
    SourceCheck => source_check: [test_media_merge, test_note_merge, test_repo_merge],
    RepoCheck => repo_check: [test_citation_merge, test_note_merge],
    MediaCheck => media_check: [test_citation_merge, test_note_merge],
    SourceSourceCheck => source_source_check: [test_citation_cross_merge, test_citation_merge],
    BirthCheck => birth_check: [test_birth_loss, test_death_merge, test_second_birth, test_second_death],
    PersonPersonCheck => person_person_check: [test_person_cross, test_person_merge, test_person_self],
    ParentFamilyPersonCheck => parent_family_person_check: [test_person_merge],
    FamilyPersonCheck => family_person_check: [test_childref_already, test_childref_notyet, test_fam_mother_merge, test_fam_none_merge, test_ldsord, test_ldsord_cross, test_ldsord_self, test_merge_fam, test_multi_rel, test_no_fam_merge, test_titanic_no_fam],
    FamilyMergeCheck => family_merge_check: [test_child_parent_merge_no_father, test_child_parent_merge_no_father_swapped, test_childref_already, test_childref_notyet, test_father_son_merge, test_father_swapped, test_ldsord, test_no_father, test_no_mother_swapped, test_regular_merge],
}

/// Every case of the fixture has its test above.
#[test]
fn every_case_is_ported() {
    let fixture = common::fixture("merge_ref_oracle.json");
    assert_eq!(fixture["cases"].as_array().expect("cases").len(), 56);
}
