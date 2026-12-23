//! `-a report` (gramps/cli/plug/__init__.py) on Gramps' example tree: the ancestor tree written as PDF and as SVG, and the option listings of `show=`. Each run gets its own `SAGAHOME` and `GRAMPSHOME`, so no saved report option of the user is read.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps")
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("saga-report-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("directory");
    dir
}

fn report(dir: &Path, options: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_saga"))
        .env("SAGAHOME", dir.join("home"))
        .env("GRAMPSHOME", dir.join("home"))
        .env("LANGUAGE", "en")
        .arg("-i")
        .arg(example())
        .arg("-a")
        .arg("report")
        .arg("-p")
        .arg(options)
        .output()
        .expect("saga runs")
}

#[test]
fn ancestor_chart_as_pdf_adds_the_extension() {
    let dir = scratch("pdf");
    let of = dir.join("tree");
    let output = report(
        &dir,
        &format!("name=ancestor_chart,pid=I0044,maxgen=4,of={}", of.display()),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = std::fs::read(dir.join("tree.pdf")).expect("tree.pdf written");
    assert!(pdf.starts_with(b"%PDF-"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ancestor_chart_as_svg_with_a_title() {
    let dir = scratch("svg");
    let of = dir.join("tree.svg");
    let output = report(
        &dir,
        &format!(
            "name=ancestor_chart,pid=I0044,off=svg,report_title=1,scale_tree=2,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("tree.svg written");
    assert!(svg.contains("Ancestor Graph for"), "title drawn");
    assert!(svg.contains("Garner"), "names drawn");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn show_lists_the_options_and_their_values() {
    let dir = scratch("show");
    let output = report(&dir, "name=ancestor_chart,show=all");
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("   Available options:"));
    assert!(out.contains("      maxgen\t\tThe number of generations to include in the tree ()"));
    assert!(out.contains("      papero\t\tPaper orientation number. (=number)"));
    let output = report(&dir, "name=ancestor_chart,show=off");
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        out.contains("      pdf\tGenerates documents in PDF format (.pdf)."),
        "{out}"
    );
    let output = report(&dir, "name=ancestor_chart,show=nothing");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("option 'nothing' not valid. Use 'show=all' to see all valid options."));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unknown_reports_list_the_reports_saga_makes() {
    let dir = scratch("unknown");
    let output = report(&dir, "name=simple_book_title");
    let err = String::from_utf8_lossy(&output.stderr);
    assert!(err.contains("Unknown report name.\n Available names are:\n   ancestor_chart            - Ancestor Tree\n"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// "Do not scale tree" without "Resize Page": Gramps prints the tree over several pages; Saga tiles it, with an assembly plan first.
#[test]
fn a_large_tree_is_tiled_over_sheets() {
    let dir = scratch("tiled");
    let of = dir.join("tiled.pdf");
    let pages = |options: &str| {
        let output = report(
            &dir,
            &format!(
                "name=ancestor_chart,pid=I0001,maxgen=6,{options}of={}",
                of.display()
            ),
        );
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let pdf = std::fs::read(&of).expect("tiled.pdf written");
        let count = |pat: &[u8]| pdf.windows(pat.len()).filter(|w| *w == pat).count();
        count(b"/Type/Page") - count(b"/Type/Pages")
    };
    let tiled = pages("");
    assert!(tiled > 2, "{tiled} pages");
    assert_eq!(pages("assembly=False,"), tiled - 1, "no assembly plan");
    assert_eq!(pages("scale_tree=2,"), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn descendant_charts_as_svg() {
    let dir = scratch("descend");
    let of = dir.join("descend.svg");
    let output = report(
        &dir,
        &format!(
            "name=descend_chart,pid=I0044,maxgen=3,off=svg,report_title=1,scale_tree=2,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("descend.svg written");
    assert!(svg.contains("Descendant Chart for"), "title drawn");
    assert!(svg.contains("Martel, Luella Jacques"), "spouse drawn");
    let of = dir.join("family.svg");
    let output = report(
        &dir,
        &format!(
            "name=family_descend_chart,pid=F0017,maxgen=3,off=svg,report_title=2,scale_tree=2,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("family.svg written");
    assert!(svg.contains("Family Chart for"), "title drawn");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fan chart, as a full circle in SVG and as Gramps' default half circle in PDF.
#[test]
fn fan_chart_as_svg_and_pdf() {
    let dir = scratch("fan");
    let of = dir.join("fan.svg");
    let output = report(
        &dir,
        &format!(
            "name=fan_chart,pid=I0001,maxgen=6,circle=0,off=svg,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("fan.svg written");
    assert!(svg.contains("Generation Fan Chart for"), "title drawn");
    assert!(svg.contains("Sarah Suzanne"), "centre person drawn");
    assert!(svg.contains("rotate("), "text turned");
    let of = dir.join("fan.pdf");
    let output = report(
        &dir,
        &format!("name=fan_chart,pid=I0044,off=pdf,of={}", of.display()),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        std::fs::read(&of)
            .expect("fan.pdf written")
            .starts_with(b"%PDF")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The family lines graph, laid out by Saga, with a photograph from the example tree's media.
#[test]
fn family_lines_as_svg() {
    let dir = scratch("familylines");
    let of = dir.join("lines.svg");
    let upstream = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_saga"))
        .env("GRAMPSHOME", dir.join("home"))
        .env("GRAMPS_RESOURCES", &upstream)
        .arg("-i")
        .arg(upstream.join("example/gramps/example.gramps"))
        .args(["-a", "report", "-p"])
        .arg(format!(
            "name=familylines_graph,gidlist=I0044,off=svg,of={}",
            of.display()
        ))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("lines.svg written");
    assert!(svg.contains("Garner, Eugene Stanley"), "people drawn");
    assert!(
        svg.contains("data:image/jpeg;base64,"),
        "photograph embedded"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The ancestor tree in the Médaillons and Arbre vivant themes, with the portrait of the root person cut from a group photograph of the example tree.
#[test]
fn themed_trees_with_portraits_as_svg() {
    let dir = scratch("themes");
    let upstream = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream");
    for theme in ["medaillons", "arbre-vivant"] {
        let of = dir.join(format!("{theme}.svg"));
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_saga"))
            .env("GRAMPSHOME", dir.join("home"))
            .env("GRAMPS_RESOURCES", &upstream)
            .arg("-i")
            .arg(upstream.join("example/gramps/example.gramps"))
            .args(["-a", "report", "-p"])
            .arg(format!(
                "name=ancestor_chart,pid=I1123,maxgen=3,theme={theme},portraits=True,scale_tree=2,off=svg,of={}",
                of.display()
            ))
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        let svg = std::fs::read_to_string(&of).expect("tree written");
        assert!(svg.contains("Garner, Robert F."), "{theme}: people drawn");
        assert_eq!(
            svg.matches("data:image/jpeg;base64,").count(),
            1,
            "{theme}: one portrait"
        );
        assert!(
            svg.contains("<clipPath id=\"item-clip1\">"),
            "{theme}: portrait clipped"
        );
        assert_eq!(svg.contains("id=\"trunk\""), theme == "arbre-vivant");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The relationship graph of a person's ancestors, laid out by Saga.
#[test]
fn relationship_graph_as_svg() {
    let dir = scratch("relgraph");
    let of = dir.join("rel.svg");
    let output = report(
        &dir,
        &format!(
            "name=rel_graph,filter=3,pid=I0044,inc_id=1,off=svg,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("rel.svg written");
    assert!(
        svg.contains("Garner, Robert W. (I0106)"),
        "a parent drawn: {svg}"
    );
    assert!(svg.contains("id=\"I0044\""), "centre person drawn");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The statistics charts, each from a new page, and the timeline over its pages.
#[test]
fn statistics_and_timeline_as_svg() {
    let dir = scratch("statistics");
    let of = dir.join("stats.svg");
    let output = report(
        &dir,
        &format!(
            "name=statistics_chart,data_gender=True,data_bmonth=False,data_age=False,off=svg,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let svg = std::fs::read_to_string(&of).expect("stats.svg written");
    assert!(
        svg.contains("Gender -- Persons born"),
        "the gender chart: {svg}"
    );
    let of = dir.join("timeline.svg");
    let output = report(
        &dir,
        &format!(
            "name=timeline,filter=1,pid=I0104,off=svg,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let first = std::fs::read_to_string(&of).expect("timeline.svg written");
    assert!(
        first.contains("Timeline Chart -- Sorted by Birth Date"),
        "title on the first page"
    );
    let second = std::fs::read_to_string(dir.join("timeline-2.svg")).expect("a second page");
    assert!(
        !second.contains("Timeline Chart"),
        "the title on the first page only"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The calendar: a page per month.
#[test]
fn calendar_as_pdf() {
    let dir = scratch("calendar");
    let of = dir.join("calendar.pdf");
    let output = report(
        &dir,
        &format!("name=calendar,year=1990,papero=1,of={}", of.display()),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = std::fs::read(&of).expect("calendar.pdf written");
    let pages = pdf
        .windows(10)
        .filter(|w| w == b"/Type/Page" || w == b"/Type /Pag")
        .count();
    assert!(pdf.starts_with(b"%PDF") && pages >= 12, "{pages} pages");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A graph: Gramps' Graphviz PDF format names give Saga's PDF, and the Graphviz options are accepted.
#[test]
fn hourglass_graph_as_pdf_and_svg() {
    let dir = scratch("hourglass");
    let of = dir.join("hourglass");
    let output = report(
        &dir,
        &format!(
            "name=hourglass_graph,pid=I0044,maxdescend=2,maxascend=3,off=gvpdf,rank_dir=LR,dpi=300,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = std::fs::read(dir.join("hourglass.pdf")).expect("hourglass.pdf written");
    assert!(pdf.starts_with(b"%PDF-"));
    let of = dir.join("hourglass.svg");
    let output = report(
        &dir,
        &format!(
            "name=hourglass_graph,pid=I0044,off=svg,h_pages=2,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert!(
        dir.join("hourglass-2.svg").exists(),
        "tiled over two sheets and a plan"
    );
    let svg = std::fs::read_to_string(dir.join("hourglass-2.svg")).expect("sheet written");
    assert!(svg.contains("<svg"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_text_report_in_plain_text_html_and_pdf() {
    let dir = scratch("text");
    let of = dir.join("noa");
    let output = report(
        &dir,
        &format!(
            "name=number_of_ancestors,pid=I0044,linechars=60,of={}",
            of.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let txt = std::fs::read_to_string(dir.join("noa.txt")).expect("noa.txt written");
    assert!(
        txt.contains("Number of Ancestors for Garner von Zieliński, Lewis Anderson\n"),
        "the title wraps at 60: {txt}"
    );
    assert!(
        txt.contains("Generation 3 has 4 individuals. (100.00%)"),
        "{txt}"
    );
    assert!(
        txt.lines().all(|l| l.chars().count() <= 60),
        "60 characters per line: {txt}"
    );

    let html = dir.join("noa.html");
    let output = report(
        &dir,
        &format!(
            "name=number_of_ancestors,pid=I0044,off=html,css=Web_Basic-Ash.css,of={}",
            html.display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let page = std::fs::read_to_string(&html).expect("noa.html written");
    assert!(page.contains("Generation 2 has 2 individuals."), "{page}");
    assert!(
        dir.join("noa").join("grampstextdoc.css").exists(),
        "the report's styles in the page's folder, as Gramps writes them"
    );
    // As in Gramps, `css` is read before the options of the command line are applied: only a saved value links a style sheet.
    assert!(!dir.join("noa").join("grampshtml.css").exists());

    let output = report(
        &dir,
        &format!(
            "name=number_of_ancestors,pid=I0044,off=pdf,of={}",
            dir.join("noa").display()
        ),
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = std::fs::read(dir.join("noa.pdf")).expect("noa.pdf written");
    assert!(pdf.starts_with(b"%PDF-"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_genealogy_text_reports_in_plain_text() {
    let dir = scratch("text-reports");
    for (name, title) in [
        (
            "ancestor_report",
            "Ahnentafel Report for Garner von Zieliński, Lewis Anderson Sr",
        ),
        (
            "descend_report",
            "Descendants of Garner von Zieliński, Lewis Anderson",
        ),
        (
            "det_ancestor_report",
            "Ancestral Report for Garner von Zieliński, Lewis Anderson",
        ),
        (
            "det_descendant_report",
            "Descendant Report for Garner von Zieliński, Lewis Anderson",
        ),
        (
            "endofline_report",
            "End of Line Report for Garner von Zieliński, Lewis Anderson",
        ),
        (
            "kinship_report",
            "Kinship Report for Garner von Zieliński, Lewis Anderson",
        ),
    ] {
        let of = dir.join(name);
        let output = report(&dir, &format!("name={name},pid=I0044,of={}", of.display()));
        assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
        let txt = std::fs::read_to_string(dir.join(format!("{name}.txt")))
            .unwrap_or_else(|err| panic!("{name}.txt written: {err}"));
        assert!(txt.contains(title), "{name}: {txt}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_reports_of_the_whole_tree_in_plain_text() {
    let dir = scratch("tree-reports");
    for (name, title) in [
        ("summary", "Database Summary Report"),
        ("notelinkreport", "Note Link Check Report"),
        ("family_group,family_id=F0017", "Family Group Report"),
        ("indiv_complete,pid=I0044", "Complete Individual Report"),
        ("records", "Records"),
    ] {
        let (name, extra) = name.split_once(',').unwrap_or((name, ""));
        let extra = if extra.is_empty() {
            String::new()
        } else {
            format!(",{extra}")
        };
        let of = dir.join(name);
        let output = report(&dir, &format!("name={name}{extra},of={}", of.display()));
        assert_eq!(output.status.code(), Some(0), "{name}: {output:?}");
        let txt = std::fs::read_to_string(dir.join(format!("{name}.txt")))
            .unwrap_or_else(|err| panic!("{name}.txt written: {err}"));
        assert!(txt.contains(title), "{name}: {txt}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `-a book` (gramps/cli/arghandler.py, `cl_book`): the books of `books.xml` in the user data directory, made in PDF.
fn book(dir: &Path, options: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_saga"))
        .env("SAGAHOME", dir.join("home"))
        .env("GRAMPSHOME", dir.join("home"))
        .env("LANGUAGE", "en")
        .arg("-i")
        .arg(example())
        .arg("-a")
        .arg("book")
        .arg("-p")
        .arg(options)
        .output()
        .expect("saga runs")
}

#[test]
fn a_book_of_text_reports_in_pdf() {
    let dir = scratch("book");
    let data = dir.join("home/saga");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        data.join("books.xml"),
        r#"<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Family" database="Example">
    <item name="descend_report">
      <option name="pid" type="unicode" value="I0044"/>
      <option name="gen" type="int" value="2"/>
      <style name="default"/>
    </item>
    <item name="summary"><style name="default"/></item>
  </book>
  <book name="Missing" database="Example">
    <item name="summary"><style name="default"/></item>
    <item name="descend_report">
      <option name="pid" type="unicode" value="I9999"/>
      <style name="default"/>
    </item>
  </book>
  <book name="Full" database="Example">
    <item name="simple_book_title"><style name="default"/></item>
    <item name="table_of_contents"><style name="default"/></item>
    <item name="det_descendant_report">
      <option name="pid" type="unicode" value="I0044"/>
      <option name="gen" type="int" value="2"/>
      <style name="default"/>
    </item>
    <item name="alphabetical_index"><style name="default"/></item>
  </book>
  <book name="Chart" database="Example">
    <item name="ancestor_chart,BKI"><style name="default"/></item>
  </book>
</booklist>
"#,
    )
    .unwrap();

    let output = book(&dir, "name=Nowhere");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "Unknown book name.\n Available names are:\n   Chart\n   Family\n   Full\n   Missing\n"
        ),
        "{stderr}"
    );

    let of = dir.join("family");
    let output = book(&dir, &format!("name=Family,of={}", of.display()));
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let pdf = std::fs::read(dir.join("family.pdf")).expect("family.pdf written");
    assert!(pdf.starts_with(b"%PDF-"));

    let of = dir.join("full");
    let output = book(&dir, &format!("name=Full,of={}", of.display()));
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("Failed"), "{stderr}");
    let pdf = std::fs::read(dir.join("full.pdf")).expect("full.pdf written");
    assert!(pdf.starts_with(b"%PDF-"));

    let of = dir.join("missing");
    let output = book(&dir, &format!("name=Missing,of={}", of.display()));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(
            "Failed to make 'Descendant Report' report.\nPerson I9999 is not in the Database\n"
        ),
        "{stderr}"
    );
    assert!(!dir.join("missing.pdf").exists());

    let of = dir.join("chart");
    let output = book(&dir, &format!("name=Chart,of={}", of.display()));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("Failed to make 'Ancestor Chart' report."),
        "{stderr}"
    );

    let output = book(&dir, "name=Family,show=off");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("pdf\tGenerates documents in PDF format (.pdf)."),
        "{stdout}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
