//! The themes of the books (`saga_reports::themed`), Saga's own: what a book keeps of its look.

use saga_calc::pyvalue::PyValue;
use saga_reports::docgen::PAPER_PORTRAIT;
use saga_reports::drawreport::output::PaperChoice;
use saga_reports::registry::get_reg_bookitems;
use saga_reports::report::book::{Book, BookList, book_item};
use saga_reports::report::constants::CATEGORY_TEXT;
use saga_reports::report::paper::paper_sizes;
use saga_reports::report::run::write_book_file;
use saga_reports::themed::{BookLook, Records, Surroundings, Theme};

mod common;

/// Every text report on Gramps' example, in one book of a theme, with the maps and the records.
fn write_every_page(theme: Theme) {
    let db = common::example_db();
    let mut book = Book::new();
    let reports = get_reg_bookitems();
    let reports = reports
        .iter()
        .filter(|p| p.implemented() && p.category == CATEGORY_TEXT);
    let mut chapters = 0;
    for pdata in reports {
        let mut item = book_item(db, pdata.id, "").unwrap();
        item.apply_options();
        let known = item.option_class.menu.get_all_option_names();
        let options = [
            ("pid", "I0044"),
            ("family_id", "F0017"),
            ("places", "P0441 P0860"),
            ("tag", "ToDo"),
            ("title", "A book"),
        ];
        let options = options
            .into_iter()
            .filter(|(name, _)| known.iter().any(|k| k == name))
            .map(|(name, value)| (name.to_owned(), PyValue::Str(value.to_owned())));
        item.update_options(&options.collect());
        item.apply_options();
        book.append_item(item);
        chapters += 1;
    }
    assert_eq!(chapters, 19);
    book.look = Some(BookLook {
        theme,
        map: true,
        records: Records::PagePerRecord,
    });
    let sizes = paper_sizes();
    let a4 = sizes.iter().find(|p| p.get_name() == "A4").unwrap();
    let paper = PaperChoice {
        size: a4.clone(),
        orientation: PAPER_PORTRAIT,
        margins: [2.54; 4],
    };
    let around = Surroundings {
        word: &|_, text| text.split('|').next().unwrap_or_default().to_owned(),
        tile: &|_, _, _| None,
    };
    let file = std::env::temp_dir().join(format!(
        "saga-book-{}-{}.pdf",
        theme.id(),
        std::process::id()
    ));
    let name = file.to_string_lossy().into_owned();
    let made = write_book_file(
        db,
        &mut book,
        saga_reports::docgen::DocFormat::Pdf,
        &paper,
        &around,
        &name,
    );
    assert!(
        made.is_ok(),
        "{:?}",
        made.err().map(|e| (e.item, e.messages))
    );
    let bytes = std::fs::read(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert!(bytes.starts_with(b"%PDF"));
    let page = b"/Type/Page/";
    let pages = bytes.windows(page.len()).filter(|w| *w == page).count();
    assert!(pages >= chapters, "{pages} pages");
}

#[test]
fn album_makes_every_page() {
    write_every_page(Theme::Album);
}

#[test]
fn recit_makes_every_page() {
    write_every_page(Theme::Recit);
}

#[test]
fn lignees_makes_every_page() {
    write_every_page(Theme::Lignees);
}

#[test]
fn a_book_keeps_its_theme() {
    let mut list = BookList::empty("unused.xml");
    let looks = [
        None,
        Some(BookLook {
            theme: Theme::Album,
            map: false,
            records: Records::None,
        }),
        Some(BookLook {
            theme: Theme::Lignees,
            map: true,
            records: Records::PagePerRecord,
        }),
    ];
    for (i, look) in looks.iter().enumerate() {
        let mut book = Book::new();
        book.set_name(&i.to_string());
        book.look = *look;
        list.set_book(&i.to_string(), book);
    }
    let xml = list.to_xml();
    assert_eq!(xml.matches("<theme ").count(), 2, "{xml}");
    let mut again = BookList::empty("unused.xml");
    again.parse_text(&xml, &|_| None).unwrap();
    for (i, look) in looks.iter().enumerate() {
        let book = again.get_book(&i.to_string()).unwrap();
        assert_eq!(book.look, *look);
    }
}

#[test]
fn an_unknown_theme_leaves_the_book_as_gramps_makes_it() {
    let mut list = BookList::empty("unused.xml");
    let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Later" database="x">
    <theme name="neon" map="1" records="page"/>
  </book>
</booklist>"#;
    list.parse_text(xml, &|_| None).unwrap();
    assert_eq!(list.get_book("Later").unwrap().look, None);
}
