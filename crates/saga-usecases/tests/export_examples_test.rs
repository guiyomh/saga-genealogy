//! What Saga writes in the files it exports: the examples of `docs/specs/examples/export.toml`, which the user reads, and trees drawn at random. The specification is `docs/specs/exporter.md`.

mod common;

use std::collections::BTreeMap;
use std::path::Path;

use common::imported::import;
use common::invented::{Invented, everyone, named, stored, tables, texts, tree};
use common::written::dangling;
use common::{TempDir, drawn, standard70};
use proptest::prelude::*;
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_usecases::exchange::{
    Content, ExportChoice, ExportFormat, ExportReport, GedcomVersion, export_tree,
};
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/export.toml");
const FORMATS: [(&str, ExportFormat); 2] = [
    ("gedcom", ExportFormat::Gedcom),
    ("gramps", ExportFormat::GrampsXml),
];

/// The day of the exports, 2026-12-31.
const DAY: f64 = 1_798_675_200.0;

fn examples(kind: &str) -> Vec<Table> {
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 3, "example, date and ancestors");
    tables(&file, kind)
}

/// The whole tree, as text.
fn whole(format: ExportFormat) -> ExportChoice {
    ExportChoice {
        format,
        compress: false,
        hide_living: false,
        private: false,
        ..ExportChoice::default()
    }
}

fn export(db: &DbGeneric, path: &Path, choice: &ExportChoice) -> Result<ExportReport, Vec<String>> {
    saga_db::clock::set_fixed(Some(DAY));
    export_tree(db, path, choice, &mut NoUser)
}

/// The file of the tree.
fn written(dir: &TempDir, db: &DbGeneric, choice: &ExportChoice) -> String {
    let report = export(db, &dir.file("written"), choice).unwrap();
    std::fs::read_to_string(report.path).unwrap()
}

/// The lines between the header and the end of a file, without when each record was changed.
fn records(text: &str, format: ExportFormat) -> String {
    let (start, end, changed) = match format {
        ExportFormat::Gedcom => (
            "0 @SUBM@ SUBM\n1 NAME Unknown\n1 _NONE Y\n",
            "0 TRLR\n",
            "1 CHAN\n2 DATE 31 DEC 2026\n3 TIME 00:00:00\n",
        ),
        ExportFormat::GrampsXml => ("  </header>\n", "</database>", " change=\"1798675200\""),
    };
    let (_, text) = text.split_once(start).expect("a header");
    let (text, _) = text.split_once(end).expect("an end");
    text.replace(changed, "")
}

#[test]
fn each_tree_is_written_as_expected() {
    saga_db::clock::set_fixed(Some(DAY));
    let dir = TempDir::new("export-examples");
    let mut wrong = Vec::new();
    for example in examples("example") {
        for key in example.keys() {
            let known = ["name", "tree", "gedcom", "gramps"];
            assert!(known.contains(&key.as_str()), "unknown key {key}");
        }
        let db = tree(&tables(&example, "tree"));
        for (key, format) in FORMATS {
            let found = records(&written(&dir, &db, &whole(format)), format);
            if example.get(key).and_then(Value::as_str) != Some(&found) {
                wrong.push(format!("## {}, {key}\n{found}", example["name"]));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_date_is_written_as_expected() {
    let dir = TempDir::new("export-dates");
    for rule in examples("date") {
        for example in tables(&rule, "examples") {
            let mut someone = Table::new();
            someone.insert("name".to_owned(), "Martin, Jean".into());
            someone.insert("birth".to_owned(), example["tree"].clone());
            let db = tree(&[someone]);
            for (key, format) in FORMATS {
                let expected = texts(&example, key)[0];
                let expected = match format {
                    ExportFormat::Gedcom => format!("\n1 BIRT\n2 DATE {expected}\n"),
                    ExportFormat::GrampsXml => {
                        format!("\n      <type>Birth</type>\n      {expected}\n")
                    }
                };
                let text = written(&dir, &db, &whole(format));
                assert!(
                    text.contains(&expected),
                    "{}: {example}\n{text}",
                    rule["name"]
                );
            }
        }
    }
}

#[test]
fn the_ancestors_of_someone_are_written_and_nobody_else() {
    let dir = TempDir::new("export-ancestors");
    for example in examples("ancestors") {
        let db = tree(&tables(&example, "tree"));
        let expected = texts(&example, "written");
        for (_, format) in FORMATS {
            let choice = ExportChoice {
                content: Content::Ancestors(named(&db, texts(&example, "of")[0])),
                ..whole(format)
            };
            let report = export(&db, &dir.file("ancestors"), &choice).unwrap();
            assert_eq!(report.people, expected.len());
            let mut back = DbGeneric::new();
            let name = report.path.file_name().unwrap().to_str().unwrap();
            import(&dir, &mut back, name, &std::fs::read(&report.path).unwrap()).unwrap();
            let people = everyone(&back);
            let mut names: Vec<&str> = people.iter().map(|p| texts(p, "name")[0]).collect();
            names.sort_unstable();
            assert_eq!(names, expected, "{}, {format:?}", example["name"]);
        }
    }
}

/// Someone with this name and this note.
fn someone(name: &str, note: &str) -> DbGeneric {
    let mut about = Table::new();
    about.insert("name".to_owned(), name.into());
    about.insert("note".to_owned(), note.into());
    tree(&[about])
}

#[test]
fn the_file_takes_the_extension_of_its_format_and_replaces_the_one_before() {
    let dir = TempDir::new("export-file");
    for (_, format) in FORMATS {
        let long = export(
            &someone("Martin, Jean", &"long ".repeat(500)),
            &dir.file("tree"),
            &whole(format),
        );
        let path = long.unwrap().path;
        let expected = match format {
            ExportFormat::Gedcom => "tree.ged",
            ExportFormat::GrampsXml => "tree.gramps",
        };
        assert_eq!(path, dir.file(expected));
        let db = someone("Petit, Luc", "short");
        assert_eq!(export(&db, &path, &whole(format)).unwrap().path, path);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("long"));
        assert_eq!(
            text,
            written(&dir, &db, &whole(format)).replace("written.ged", "tree.ged")
        );
    }
}

#[test]
fn a_file_of_gramps_is_compressed_unless_asked_otherwise() {
    let dir = TempDir::new("export-compressed");
    let db = someone("Martin, Jean", "A note");
    let choice = ExportChoice {
        compress: true,
        ..whole(ExportFormat::GrampsXml)
    };
    assert!(ExportChoice::default().compress);
    let path = export(&db, &dir.file("tree"), &choice).unwrap().path;
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.starts_with(&[0x1F, 0x8B]), "gzip");
    let mut back = DbGeneric::new();
    import(&dir, &mut back, "back.gramps", &bytes).unwrap();
    assert_eq!(everyone(&back), everyone(&db));
    // GEDCOM is never compressed.
    let choice = ExportChoice {
        format: ExportFormat::Gedcom,
        ..choice
    };
    assert!(written(&dir, &db, &choice).starts_with("0 HEAD\n"));
}

#[test]
fn an_export_that_cannot_be_written_says_so_and_leaves_no_file() {
    let dir = TempDir::new("export-nowhere");
    let db = someone("Martin, Jean", "A note");
    for (_, format) in FORMATS {
        let errors = export(&db, &dir.file("missing/tree"), &whole(format)).unwrap_err();
        assert!(!errors.is_empty() && !errors[0].trim().is_empty());
    }
    assert!(!dir.file("missing").exists());
}

/// Known, left as it is (`docs/specs/exporter.md`): a GEDCOM says in which folder of the computer it was written, often with the name of its user.
#[test]
fn a_gedcom_says_where_it_was_written() {
    let dir = TempDir::new("export-folder");
    let db = someone("Martin, Jean", "A note");
    let folder = dir.0.to_string_lossy().into_owned();
    let [gedcom, gramps] = FORMATS.map(|(_, format)| written(&dir, &db, &whole(format)));
    assert!(gedcom.contains(&format!("\n1 FILE {folder}")));
    assert!(!gramps.contains(&folder));
}

/// Known, left as it is: a GEDCOM gives the whole path of an image on the computer, where Gramps' file keeps the path of the tree.
#[test]
fn a_gedcom_gives_the_whole_path_of_an_image() {
    let dir = TempDir::new("export-image");
    let mut about = Table::new();
    about.insert("name".to_owned(), "Martin, Jean".into());
    about.insert("media".to_owned(), "photos/jean.jpg".into());
    let db = tree(&[about]);
    let [gedcom, gramps] = FORMATS.map(|(_, format)| written(&dir, &db, &whole(format)));
    assert!(gramps.contains("<file src=\"photos/jean.jpg\""));
    let (_, image) = gedcom.split_once(" OBJE\n1 FILE ").expect("an image");
    let path = Path::new(image.lines().next().unwrap());
    assert!(
        path.is_absolute() && path.ends_with("photos/jean.jpg"),
        "{path:?}"
    );
}

/// Known, left as it is: a GEDCOM cuts the page of a citation at 248 characters.
#[test]
fn a_gedcom_cuts_a_long_page_of_a_citation() {
    let dir = TempDir::new("export-page");
    let (kept, lost) = ("k".repeat(248), "lost");
    let mut db = tree(&[Table::from_iter([
        ("name".to_owned(), Value::from("Martin, Jean")),
        ("source".to_owned(), Value::from("Census")),
    ])]);
    let mut citation = db.iter_citations().next().unwrap().unwrap();
    citation.page = format!("{kept}{lost}");
    let mut txn = db.transaction_begin("", true);
    db.commit(&mut citation, &mut txn, None);
    db.transaction_commit(&mut txn).unwrap();
    let [gedcom, gramps] = FORMATS.map(|(_, format)| written(&dir, &db, &whole(format)));
    assert!(gedcom.contains(&format!("2 PAGE {kept}\n")));
    assert!(gramps.contains(&format!("<page>{kept}{lost}</page>")));
}

/// The lines that are not GEDCOM: a level, one more than the line before at most, a word in capitals, 255 characters at most.
fn malformed(text: &str) -> Vec<String> {
    let mut before = 0;
    let mut wrong = Vec::new();
    for line in text.lines() {
        let mut words = line.split(' ');
        let level: Option<usize> = words.next().and_then(|level| level.parse().ok());
        let mut tag = words.next().unwrap_or_default();
        if tag.starts_with('@') {
            tag = words.next().unwrap_or_default();
        }
        let is_tag = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        let good = !tag.is_empty() && tag.chars().all(is_tag) && line.chars().count() <= 255;
        match level {
            Some(level) if good && level <= before + 1 => before = level,
            _ => wrong.push(line.to_owned()),
        }
    }
    wrong
}

/// Every record of a tree, but when it was last changed: a place that the file names too is found again, and marked as changed.
fn undated(db: &DbGeneric) -> BTreeMap<String, serde_json::Value> {
    let mut records = stored(db);
    for record in records.values_mut() {
        record["change"] = 0.into();
    }
    records
}

#[test]
fn whatever_the_tree_the_file_is_well_formed_and_an_import_leaves_the_rest_alone() {
    let dir = TempDir::new("export-drawn");
    let note = "\\PC{0,30}[ \n@&<>/]{0,3}\\PC{0,600}";
    drawn::runner(100)
        .run(&(drawn::people(), note), |(mut people, note)| {
            people[0].insert("note".to_owned(), note.into());
            let mut invented = Invented::new();
            invented.people(&people);
            let mut db = invented.done();
            let notes_back = |version| {
                let choice = ExportChoice {
                    version,
                    ..whole(ExportFormat::Gedcom)
                };
                let text = written(&dir, &db, &choice);
                let mut back = DbGeneric::new();
                import(&dir, &mut back, "back.ged", text.as_bytes()).unwrap();
                let notes = back.iter_notes().map(|note| note.unwrap().get());
                let mut notes: Vec<String> = notes.collect();
                notes.sort();
                (text, notes)
            };
            let (_, notes) = notes_back(GedcomVersion::V551);
            let (seven, notes_of_seven) = notes_back(GedcomVersion::V70);
            prop_assert_eq!(standard70::deviations(&seven), Vec::<String>::new());
            prop_assert_eq!(notes_of_seven, notes);
            for (_, format) in FORMATS {
                let choice = whole(format);
                let text = written(&dir, &db, &choice);
                prop_assert_eq!(dangling(&text, format), Vec::<String>::new());
                if format == ExportFormat::Gedcom {
                    prop_assert_eq!(malformed(&text), Vec::<String>::new());
                }
                // Back in the tree it comes from, the file adds everyone again and changes nobody.
                let (before, count) = (undated(&db), db.get_number_of_people());
                let name = match format {
                    ExportFormat::Gedcom => "again.ged",
                    ExportFormat::GrampsXml => "again.gramps",
                };
                import(&dir, &mut db, name, text.as_bytes()).unwrap();
                prop_assert_eq!(db.get_number_of_people(), 2 * count);
                let after = undated(&db);
                for (handle, record) in &before {
                    prop_assert_eq!(after.get(handle), Some(record));
                }
            }
            Ok(())
        })
        .unwrap();
}
