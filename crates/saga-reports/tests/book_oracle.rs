//! Compares Saga's books (`saga_reports::report::book`, port of gramps/gen/plug/report/_book.py) with what `port/tools/oracle/book_fixture.py` records from Gramps: book lists read from `books.xml` and written back, the style sheet of a book, and books made as `cl_book` makes them.

mod common;

use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::asciidoc::AsciiDoc;
use saga_reports::docgen::recording::RecordingTextDoc;
use saga_reports::docgen::{Doc, PAPER_PORTRAIT, PaperStyle, StyleSheet};
use saga_reports::registry::ReportClass;
use saga_reports::registry::get_reg_bookitems;
use saga_reports::report::book::{
    Book, BookItem, BookList, WriteItem, append_styles, book_item, prepare_book, write_book,
};
use saga_reports::report::options::{OptionsClass, report_collection};
use saga_reports::report::subject::subject;
use saga_reports::textreport::{
    descendreport, endoflinereport, kinshipreport, numberofancestorsreport, summary,
};
use serde_json::{Value, json};

use common::{example_db, fixture, numbers, report};

/// The book items of the fixture, with the options of example.gramps.
fn make_item(name: &str) -> Option<BookItem> {
    let pdata = get_reg_bookitems().into_iter().find(|p| p.id == name)?;
    let class: Box<dyn OptionsClass> = match name {
        "summary" => Box::new(summary::SummaryOptions),
        "descend_report" => Box::new(descendreport::DescendantOptions),
        "kinship_report" => Box::new(kinshipreport::KinshipOptions),
        "number_of_ancestors" => Box::new(numberofancestorsreport::NumberOfAncestorsOptions),
        "endofline_report" => Box::new(endoflinereport::EndOfLineOptions),
        _ => return None,
    };
    let collection = report_collection("").expect("no file");
    BookItem::new("Example", pdata, class, collection).map(|(item, _)| item)
}

fn write_of(item: &BookItem) -> Option<&'static WriteItem> {
    Some(match item.reportclass {
        ReportClass::SummaryReport => &summary::write_report,
        ReportClass::DescendantReport => &descendreport::write_report,
        ReportClass::KinshipReport => &kinshipreport::write_report,
        ReportClass::NumberOfAncestorsReport => &numberofancestorsreport::write_report,
        ReportClass::EndOfLineReport => &endoflinereport::write_report,
        _ => return None,
    })
}

/// A value as the fixture types it: `[type, value]`.
fn typed(value: &PyValue) -> Vec<Value> {
    match value {
        PyValue::List(items) | PyValue::Tuple(items) => vec![
            json!("list"),
            Value::Array(items.iter().map(|v| Value::Array(typed(v))).collect()),
        ],
        PyValue::Bool(b) => vec![json!("bool"), json!(b)],
        PyValue::Int(i) => vec![json!("int"), json!(i)],
        PyValue::Float(f) => vec![json!("float"), json!(f)],
        PyValue::Str(s) => vec![json!("str"), json!(s)],
        other => vec![json!("?"), common::py_json(other)],
    }
}

fn book_json(book: &Book) -> Value {
    json!({
        "name": book.get_name(),
        "dbname": book.get_dbname(),
        "paper_name": book.get_paper_name(),
        "orientation": book.get_orientation(),
        "metric": book.get_paper_metric(),
        "size": book.get_custom_paper_size(),
        "margins": book.get_margins(),
        "format": book.get_format_name(),
        "output": book.get_output(),
        "items": book.get_item_list().iter().map(|item| json!({
            "name": item.get_name(),
            "trans_name": item.get_translated_name(),
            "category": item.get_category(),
            "style": item.get_style_name(),
            "options": item.options_dict().iter().map(|(k, v)| {
                let mut row = vec![json!(k)];
                row.extend(typed(v));
                Value::Array(row)
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

fn read_list(xml: Option<&str>) -> Result<BookList, saga_calc::pyconv::PyException> {
    let mut list = BookList::empty("unused.xml");
    if let Some(xml) = xml {
        list.parse_text(xml, &make_item)?;
    }
    Ok(list)
}

#[test]
fn book_lists_read_and_write_as_gramps_does() {
    let record = fixture("book.json");
    let mut failures = Vec::new();
    for case in record["lists"].as_array().expect("lists") {
        let name = case["name"].as_str().unwrap_or("?");
        let list = read_list(case["xml"].as_str());
        if let Some(escapes) = case["escapes"].as_str() {
            if list.as_ref().err().map(|e| e.0.as_str()) != Some(escapes) {
                failures.push(format!(
                    "{name}: Gramps raises {escapes}, Saga gives {:?}",
                    list.err()
                ));
            }
            continue;
        }
        let list = match list {
            Ok(list) => list,
            Err(e) => {
                failures.push(format!("{name}: Saga raises {e}"));
                continue;
            }
        };
        let books: Vec<Value> = list
            .get_book_names()
            .iter()
            .map(|n| book_json(list.get_book(n).unwrap()))
            .collect();
        if numbers(&Value::Array(books.clone())) != numbers(&case["books"]) {
            failures.push(format!(
                "{name}: books\n  gramps: {}\n  saga:   {}",
                case["books"],
                Value::Array(books)
            ));
        }
        let saved = list.to_xml();
        if saved != case["saved"].as_str().unwrap_or("") {
            failures.push(format!(
                "{name}: saved\n  gramps: {:?}\n  saga:   {saved:?}",
                case["saved"].as_str()
            ));
        }
    }
    report("book lists", &failures);
}

#[test]
fn the_style_sheet_of_a_book_is_gramps_one() {
    let record = fixture("book.json");
    let mut list = read_list(record["runs_xml"].as_str()).unwrap();
    let book = list.get_book_mut("Two reports").unwrap();
    let mut sheet = StyleSheet::new();
    for item in book.get_item_list_mut() {
        append_styles(&mut sheet, item, "/nonexistent-saga-user-data").unwrap();
    }
    let all = common::styles_json(&sheet);
    let table: serde_json::Map<String, Value> = all["table"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), json!([v[0], v[1]])))
        .collect();
    let mut cells: Vec<String> = sheet.get_cell_style_names();
    cells.sort();
    let saga = json!({"para": all["para"], "table": table, "cell": cells});
    let gramps = &record["styles"];
    let mut failures = Vec::new();
    for key in ["para", "table", "cell"] {
        if numbers(&saga[key]) != numbers(&gramps[key]) {
            failures.push(format!(
                "{key}\n  gramps: {}\n  saga:   {}",
                gramps[key], saga[key]
            ));
        }
    }
    report("book styles", &failures);
}

#[test]
fn books_are_made_as_gramps_makes_them() {
    let record = fixture("book.json");
    let db = example_db();
    saga_db::clock::set_fixed(Some(1_775_692_800.0));
    let formats = saga_reports::report::reportbase::tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let a4 = saga_reports::report::paper::paper_sizes()
        .into_iter()
        .find(|p| p.get_name() == "A4")
        .expect("A4");
    let paper = PaperStyle::new(&a4, PAPER_PORTRAIT, 2.54, 2.54, 2.54, 2.54);
    let mut failures = Vec::new();
    for run in record["runs"].as_array().expect("runs") {
        let name = run["name"].as_str().unwrap_or("?");
        let mut list = read_list(record["runs_xml"].as_str()).unwrap();
        let book = list.get_book_mut(name).unwrap();
        let sheet = prepare_book(book, "/nonexistent-saga-user-data").unwrap();
        let mut recording = RecordingTextDoc::new(&sheet, Some(paper.clone()));
        let result = write_book(db, book, &formats, &write_of, &mut recording);

        let dir = std::env::temp_dir().join(format!("saga-book-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("book.txt");
        let mut txt_doc = AsciiDoc::new(&sheet, Some(paper.clone()), None);
        txt_doc.open(path.to_str().unwrap()).unwrap();
        let txt_result = write_book(db, book, &formats, &write_of, &mut txt_doc);
        if txt_result.is_ok() {
            txt_doc.close().unwrap();
        }
        let txt = std::fs::read_to_string(&path).ok();
        std::fs::remove_dir_all(&dir).ok();
        assert_eq!(result, txt_result);

        // Gramps records the item's id and the messages; Saga's error names the item by its translated name.
        let gramps_error = run["error"].as_array().map(|e| {
            let id = e[1].as_str().unwrap_or("");
            let item = book
                .get_item_list()
                .iter()
                .find(|i| i.get_name() == id)
                .map(|i| i.get_translated_name().to_owned())
                .unwrap_or_default();
            (
                item,
                e[2].as_str().unwrap_or("").to_owned(),
                e[3].as_str().unwrap_or("").to_owned(),
            )
        });
        let saga_error = result.err().map(|e| {
            let (m1, m2) = e.error.messages();
            (e.item, m1.to_owned(), m2.to_owned())
        });
        if gramps_error != saga_error {
            failures.push(format!(
                "{name}: error\n  gramps: {gramps_error:?}\n  saga:   {saga_error:?}"
            ));
            continue;
        }
        if gramps_error.is_some() {
            continue;
        }
        // `cl_book` opens and closes the document around the reports; Saga's `write_document` does, around `write_book`.
        let mut gramps_calls = run["calls"].as_array().cloned().unwrap_or_default();
        assert_eq!(gramps_calls.first(), Some(&json!(["open", null])));
        assert_eq!(gramps_calls.last(), Some(&json!(["close"])));
        gramps_calls = gramps_calls[1..gramps_calls.len() - 1].to_vec();
        if let Some(i) = (0..gramps_calls.len().max(recording.calls.len()))
            .find(|&i| gramps_calls.get(i) != recording.calls.get(i))
        {
            failures.push(format!(
                "{name}: call {i} of {}/{}\n  gramps: {:?}\n  saga:   {:?}",
                gramps_calls.len(),
                recording.calls.len(),
                gramps_calls.get(i),
                recording.calls.get(i)
            ));
            continue;
        }
        if txt.as_deref() != run["txt"].as_str() {
            failures.push(format!("{name}: plain text differs"));
        }
    }
    report("books", &failures);
}

/// A value the fixture types.
fn untyped(kind: &Value, value: &Value) -> PyValue {
    match kind.as_str() {
        Some("list") => PyValue::List(
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|v| untyped(&v[0], &v[1]))
                .collect(),
        ),
        Some("int") => PyValue::Int(value.as_i64().unwrap()),
        Some("str") => PyValue::Str(value.as_str().unwrap().to_owned()),
        other => panic!("{other:?}"),
    }
}

/// `get_subject` of every book item Saga makes, with the options of the fixture.
#[test]
fn the_subjects_of_the_items_are_gramps_ones() {
    let record = fixture("book.json");
    let db = example_db();
    let formats = saga_reports::report::reportbase::tree_name_formats(&db.name_formats);
    saga_calc::display_name::displayer().set_name_format(&formats);
    let mut failures = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for case in record["subjects"].as_array().expect("subjects") {
        let id = case["item"].as_str().unwrap();
        let Some(mut item) = book_item(db, id, "") else {
            failures.push(format!("{id}: not made"));
            continue;
        };
        seen.insert(id.to_owned());
        let options = case["options"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                (
                    row[0].as_str().unwrap().to_owned(),
                    untyped(&row[1], &row[2]),
                )
            })
            .collect();
        item.update_options(&options);
        item.apply_options();
        let saga = subject(db, &item);
        if Some(saga.as_str()) != case["subject"].as_str() {
            failures.push(format!(
                "{id} {}: gramps {}, saga {saga:?}",
                case["options"], case["subject"]
            ));
        }
    }
    for pdata in get_reg_bookitems().iter().filter(|p| p.implemented()) {
        if !seen.contains(pdata.id) {
            failures.push(format!("{}: no subject recorded", pdata.id));
        }
    }
    report("subjects", &failures);
}

/// A person who is not in the tree gives an empty subject; Gramps fails on them.
#[test]
fn an_item_about_nobody_has_no_subject() {
    let db = example_db();
    let mut item = book_item(db, "descend_report", "").unwrap();
    let options = [("pid".to_owned(), PyValue::Str("I9999".to_owned()))];
    item.update_options(&options.into_iter().collect());
    item.apply_options();
    assert_eq!(subject(db, &item), "");
}

/// A name with quotes, or a file read in part: Gramps writes a file it cannot read again, and says nothing of the books it leaves out.
#[test]
fn a_book_list_loses_no_book_in_silence() {
    let mut list = BookList::empty("unused.xml");
    for name in ["The \"Garner\" book", "Zoé & <co>"] {
        let mut book = Book::new();
        book.set_name(name);
        book.set_dbname("/a \"tree\"/x.saga");
        list.set_book(name, book);
    }
    let again = read_list(Some(&list.to_xml())).unwrap();
    assert!(again.is_whole());
    assert_eq!(again.get_book_names(), list.get_book_names());
    assert_eq!(
        again.get_book("Zoé & <co>").unwrap().get_dbname(),
        "/a \"tree\"/x.saga"
    );
    let record = fixture("book.json");
    for case in record["lists"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        if case["escapes"].is_null() {
            let whole = read_list(case["xml"].as_str()).unwrap().is_whole();
            assert_eq!(whole, ["full", "no_file"].contains(&name), "{name}");
        }
    }
}
