//! The HTML text document (gramps/plugins/docgen/htmldoc.py, gramps/plugins/lib/libhtml.py, gramps/plugins/lib/libhtmlbackend.py, gramps/gen/plug/docbackend/docbackend.py) against Gramps, on what `port/tools/oracle/htmldoc_fixture.py` recorded.
//!
//! Each call script is replayed into Saga's `HtmlDoc`, with Gramps' style sheet read from the XML Gramps saved; the HTML file and its style sheet must be Gramps' byte for byte, except the generator meta, which names Saga, and the names made of "gramps" (`port/notes.md`, M8). The files beside them are Gramps' without its `favicon.ico`, with Saga's style sheet as `sagahtml.css` when a `css` is chosen.

mod common;

use std::path::{Path, PathBuf};

use common::fixture;
use saga_model::baseobj::FromState;
use saga_model::styledtexttag::StyledTextTag;
use saga_reports::docgen::docbackend::{Backend, PlainBackend};
use saga_reports::docgen::htmldoc::{HtmlDoc, SAGA_CSS, VERSION};
use saga_reports::docgen::replay::replay;
use saga_reports::docgen::{Doc, StyleSheet, StyleSheetList};
use saga_reports::libs::libhtml::{Html, Item, Kw};
use saga_reports::libs::libhtmlbackend::{HtmlBackend, process_spaces};
use serde_json::{Value, json};

const GRAMPS_GENERATOR: &str = "content=\"Gramps 6.0.8 http://gramps-project.org/\"";

/// The files and ids Gramps names after itself, named after Saga (`port/notes.md`, M9).
fn named_after_saga(text: &str) -> String {
    ["textdoc", "html.css", "heading", "stylednote"]
        .iter()
        .fold(text.to_owned(), |text, name| {
            text.replace(&format!("gramps{name}"), &format!("saga{name}"))
        })
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-htmldoc-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sheet(record: &Value) -> StyleSheet {
    let dir = temp_dir("styles");
    let path = dir.join("htmldoc_styles.xml");
    std::fs::write(&path, record["stylesheet_xml"].as_str().unwrap()).unwrap();
    let list = StyleSheetList::new(path.to_str().unwrap(), &StyleSheet::new()).unwrap();
    let sheet = list
        .get_style_sheet("HTML")
        .expect("the sheet HTML")
        .clone();
    std::fs::remove_dir_all(&dir).unwrap();
    sheet
}

/// `@DIR@` replaced by the run's directory in every string of a call.
fn subst(value: &Value, dir: &str) -> Value {
    match value {
        Value::String(s) => Value::String(s.replace("@DIR@", dir)),
        Value::Array(a) => Value::Array(a.iter().map(|v| subst(v, dir)).collect()),
        other => other.clone(),
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push(
                    path.strip_prefix(dir)
                        .unwrap()
                        .to_string_lossy()
                        .into_owned(),
                );
            }
        }
    }
    out.sort();
    out
}

#[test]
fn htmldoc_writes_what_gramps_writes() {
    let record = fixture("htmldoc.json");
    let sheet = sheet(&record);
    for case in record["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let settings = &case["settings"];
        let dir = temp_dir(name);
        let dir_str = dir.to_str().unwrap().to_owned();
        std::fs::create_dir(dir.join("media")).unwrap();
        std::fs::write(dir.join("media/photo.png"), b"synthetic png bytes").unwrap();
        std::fs::write(dir.join("media/scan.jpg"), b"synthetic jpeg bytes").unwrap();
        let filename = dir.join(settings["filename"].as_str().unwrap_or("report.html"));

        let mut doc = HtmlDoc::new(&sheet, None);
        if let Some(css) = settings["css"].as_str() {
            doc.set_css_filename(css);
        }
        if settings["use_table_headers"].as_bool() == Some(true) {
            doc.use_table_headers = true;
        }
        if let Some(attrs) = settings["link_attrs"].as_array() {
            let attrs: Vec<(&str, &str)> = attrs
                .iter()
                .map(|a| (a[0].as_str().unwrap(), a[1].as_str().unwrap()))
                .collect();
            doc.set_link_attrs(&attrs);
        }
        doc.open(filename.to_str().unwrap()).unwrap();
        let calls: Vec<Value> = case["calls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| subst(c, &dir_str))
            .collect();
        replay(&mut doc, &calls).unwrap_or_else(|e| panic!("{name}: {e}"));
        doc.close().unwrap();

        let written = PathBuf::from(doc.backend().unwrap().getf());
        assert_eq!(
            written.file_name().unwrap().to_str().unwrap(),
            case["file"].as_str().unwrap(),
            "{name}: file name"
        );
        let html = std::fs::read_to_string(&written)
            .unwrap()
            .replace(&dir_str, "@DIR@");
        let expected = named_after_saga(case["html"].as_str().unwrap())
            .replace(GRAMPS_GENERATOR, &format!("content=\"Saga {VERSION}\""));
        assert_eq!(html, expected, "{name}: HTML");

        let datadir = PathBuf::from(doc.backend().unwrap().datadirfull());
        assert_eq!(
            std::fs::read_to_string(datadir.join("sagatextdoc.css")).unwrap(),
            named_after_saga(case["textdoc_css"].as_str().unwrap()),
            "{name}: sagatextdoc.css"
        );
        let mut expected_files: Vec<String> = case["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| named_after_saga(f.as_str().unwrap()))
            .filter(|f| f != "favicon.ico")
            .collect();
        if settings["css"].is_string() {
            expected_files.push("sagahtml.css".to_owned());
            assert_eq!(
                std::fs::read_to_string(datadir.join("sagahtml.css")).unwrap(),
                SAGA_CSS
            );
        }
        expected_files.sort();
        assert_eq!(files(&datadir), expected_files, "{name}: support files");
        assert_eq!(
            doc.warnings.len(),
            usize::from(name == "media"),
            "{name}: warnings"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

fn lines(html: &Html, indent: &str) -> Vec<String> {
    let mut out = Vec::new();
    html.write(&mut |s: &str| out.push(s.to_owned()), indent, "");
    out
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap()
}

#[test]
fn libhtml_html_as_gramps() {
    let record = fixture("htmldoc.json");
    let cases = &record["html"];

    let mut page = Html::page(Some("A <page>"), "utf-8", "fr-FR", true, false, None);
    let div = Html::el("div", &[("id", "content"), ("class_", "main")]).with_all(vec![
        Html::new("p", vec!["one".into()], &[("inline", true.into())]).into(),
        "loose text".into(),
    ]);
    page.child_mut("body").unwrap().add(div);
    assert_eq!(page.to_string(), text(&cases["page"]["str"]));
    assert_eq!(
        lines(&page, "  "),
        cases["page"]["lines"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| text(v).to_owned())
            .collect::<Vec<_>>()
    );

    let mut xpage = Html::page(None, "utf-8", "en-GB", false, true, None);
    xpage.child_mut("div").unwrap().add(Html::el("br", &[]));
    assert_eq!(xpage.to_string(), text(&cases["xhtml_page"]["str"]));
    assert_eq!(json!(lines(&xpage, "\t")), cases["xhtml_page"]["lines"]);

    let elem = Html::new(
        "td",
        vec!["cell".into()],
        &[
            ("width", "20%".into()),
            ("class_", "X".into()),
            ("colspan", "1".into()),
            ("attr", "data-x=\"1\"".into()),
            ("inline", true.into()),
        ],
    );
    let c = &cases["sorted_attributes"];
    assert_eq!(elem.to_string(), text(&c["str"]));
    assert_eq!(json!(lines(&elem, "\t")), c["lines"]);
    assert_eq!(elem.tag(), text(&c["tag"]));
    assert_eq!(elem.attr(), text(&c["attr"]));

    let mut pre = Html::new(
        "<pre class=\"raw\">",
        vec!["ignored".into()],
        &[("indent", Kw::Flag(None))],
    );
    pre.add("body");
    let c = &cases["preformatted"];
    assert_eq!(pre.to_string(), text(&c["str"]));
    assert_eq!(json!(lines(&pre, "\t")), c["lines"]);
    assert_eq!(pre.tag(), text(&c["tag"]));
    assert_eq!(pre.attr(), text(&c["attr"]));

    let mut img = Html::el("img", &[("src", "a.jpg"), ("alt", "")]);
    img.set_attr("src=\"b.jpg\"");
    let c = &cases["self_closing_attr_set"];
    assert_eq!(img.to_string(), text(&c["str"]));
    assert_eq!(img.attr(), text(&c["attr"]));
    assert_eq!(img.tag(), text(&c["tag"]));

    let mut span = Html::new("span", vec!["x".into()], &[("class_", "c".into())]);
    span.set_tag("em");
    span.del_attr();
    span.set_inside(vec!["y".into(), "z".into()]);
    let c = &cases["tag_attr_inside"];
    assert_eq!(span.to_string(), text(&c["str"]));
    assert_eq!(
        json!(
            span.inside()
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
        ),
        c["inside"]
    );
    assert_eq!(json!(span.flat()), c["flat"]);

    let mut div = Html::new("div", Vec::new(), &[("indent", false.into())]);
    let p = Html::new("p", vec!["text".into()], &[("inline", true.into())]);
    div.add(p.clone());
    div.add("plain");
    div.replace(&Item::from("plain"), "replaced");
    div.remove(&Item::Node(p));
    div.add_all(vec![
        Html::el("hr", &[]).into(),
        Html::new(
            "a",
            vec!["link".into()],
            &[("href", "#x".into()), ("inline", true.into())],
        )
        .into(),
    ]);
    let mut ul = Html::new(
        "ul",
        vec![
            Html::new("li", vec!["a".into()], &[]).into(),
            Html::new("li", vec!["b".into()], &[]).into(),
        ],
        &[],
    );
    ul.del_inside();
    let c = &cases["replace_remove"];
    assert_eq!(div.to_string(), text(&c["str"]));
    assert_eq!(json!(lines(&div, "\t")), c["lines"]);
    assert_eq!(ul.to_string(), text(&c["deleted_inside"]));

    assert_eq!(Html::doctype(), text(&cases["doctype"]));
    assert_eq!(
        Html::doctype_with("svg", "PUBLIC", "\"-//W3C//DTD SVG 1.1//EN\""),
        text(&cases["doctype_args"])
    );
    assert_eq!(Html::xmldecl(), text(&cases["xmldecl"]));
    let php = Html::new(
        "html",
        Vec::new(),
        &[
            ("php", "<?php session_start(); ?>".into()),
            ("lang", "en".into()),
        ],
    );
    assert_eq!(php.to_string(), text(&cases["php"]));
}

#[test]
fn process_spaces_as_gramps() {
    let record = fixture("htmldoc.json");
    for case in record["process_spaces"].as_array().unwrap() {
        let (out, count) = process_spaces(text(&case[0]), case[1].as_i64().unwrap());
        assert_eq!(json!([out, count]), case[2], "{case}");
    }
}

#[test]
fn add_markup_from_styled_as_gramps() {
    let record = fixture("htmldoc.json");
    for case in record["markup"].as_array().unwrap() {
        let tags: Vec<StyledTextTag> = case["tags"]
            .as_array()
            .unwrap()
            .iter()
            .map(|state| {
                let mut tag = StyledTextTag::default();
                tag.set_object_state(state).unwrap();
                tag
            })
            .collect();
        let (t, split, escape) = (
            text(&case["text"]),
            text(&case["split"]),
            case["escape"].as_bool().unwrap(),
        );
        let html = HtmlBackend::new(None).add_markup_from_styled(t, &tags, split, escape);
        assert_eq!(html, text(&case["html"]), "{case}");
        let plain = PlainBackend::default().add_markup_from_styled(t, &tags, split, false);
        assert_eq!(plain, text(&case["plain"]), "{case}");
    }
}
