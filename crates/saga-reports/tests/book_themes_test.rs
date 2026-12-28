//! The themes of the books (`saga_reports::themed`), Saga's own: what a book keeps of its look, and what its pages say.

use saga_calc::pyvalue::PyValue;
use saga_chart::scene::Item;
use saga_reports::docgen::PAPER_PORTRAIT;
use saga_reports::drawreport::output::PaperChoice;
use saga_reports::registry::get_reg_bookitems;
use saga_reports::report::book::{Book, BookList, book_item};
use saga_reports::report::constants::CATEGORY_TEXT;
use saga_reports::report::paper::paper_sizes;
use saga_reports::report::run::{book_pages, write_book_file};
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

fn texts(items: &[Item], out: &mut Vec<String>) {
    for item in items {
        match item {
            Item::Text(run) => out.push(run.shaped.text.clone()),
            Item::Group { items, .. } | Item::Clip { items, .. } => texts(items, out),
            _ => {}
        }
    }
}

/// The words of each page of a book of `theme` on Gramps' example: the sheet of Lewis Anderson Garner (I0044), his family with Luella Martel (F0017), and his ancestors.
fn pages_of(theme: Theme) -> Vec<String> {
    let db = common::example_db();
    let mut book = Book::new();
    let items = [
        ("indiv_complete", "pid", "I0044"),
        ("family_group", "family_id", "F0017"),
        ("ancestor_report", "pid", "I0044"),
    ];
    for (report, name, value) in items {
        let mut item = book_item(db, report, "").unwrap();
        item.apply_options();
        let option = (name.to_owned(), PyValue::Str(value.to_owned()));
        item.update_options(&[option].into_iter().collect());
        item.apply_options();
        book.append_item(item);
    }
    book.look = Some(BookLook {
        theme,
        map: false,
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
    let pages = book_pages(db, &mut book, &paper, &around)
        .expect("the book has a look")
        .unwrap_or_else(|e| panic!("{:?}", (e.item, e.messages)));
    pages
        .iter()
        .map(|page| {
            let mut words = Vec::new();
            for layer in &page.layers {
                texts(&layer.items, &mut words);
            }
            words.join(" ")
        })
        .collect()
}

/// The page that says `text`, counted from 1 as the book numbers it.
fn page_saying(pages: &[String], text: &str) -> usize {
    let found = pages.iter().position(|p| p.contains(text));
    found.unwrap_or_else(|| panic!("no page says {text:?} in {pages:#?}")) + 1
}

/// What every theme says of the same people, whatever its look.
fn says_the_same_facts(pages: &[String]) {
    for (i, page) in pages.iter().enumerate() {
        assert!(page.contains("Made with Saga"), "page {}: {page}", i + 1);
        let number = (i + 1).to_string();
        assert!(
            page.split(' ').any(|w| w == number),
            "page {number}: {page}"
        );
    }
    let book = pages.join(" ");
    assert!(book.contains("Anderson Garner von Zieliński Sr"), "{book}");
    assert!(book.contains("1855 – 1911"), "{book}");
    let children = [
        "Eugene Garner",
        "Jesse Garner",
        "Raymond Garner",
        "Jennie Garner",
        "Walter Garner",
        "Daniel Garner",
        "Bertha Garner",
        "Elizabeth Garner",
    ];
    for child in children {
        assert!(book.contains(child), "{child}: {book}");
    }
    for text in [
        "Cause: Laughter",
        "Nickname Big Louie",
        "Social Security Number 123-456-7890",
        "Priests of Great Falls Church 1850 - 1867",
        "The ancestors of Anderson Numbered by the Sosa-Stradonitz method",
    ] {
        page_saying(pages, text);
    }
}

#[test]
fn album_says_the_life_the_family_and_the_ancestors() {
    let pages = pages_of(Theme::Album);
    says_the_same_facts(&pages);
    let family = page_saying(
        &pages,
        "Anderson and Luella Married on April 1, 1875 Paragould",
    );
    let page = &pages[family - 1];
    assert!(
        page.contains("Birth June 21, 1855 , Great Falls, MT, USA"),
        "{page}"
    );
    assert!(
        page.contains("Parents Robert Garner, Phoebe Zieliński"),
        "{page}"
    );
    assert!(page.contains("Parents Henry Martel, Ruth Hébert"), "{page}");
    let children = page_saying(
        &pages,
        "8 children Eugene Garner Birth : December 1, 1895, Portsmouth, OH, USA",
    );
    assert_eq!(children, family + 1);
    // The ancestors send the reader back to the sheet of the person.
    let ancestors = page_saying(
        &pages,
        "Generation 1 1 Anderson Garner von Zieliński Sr 1855 – 1911 · page 1, Great Falls",
    );
    assert_eq!(ancestors, pages.len());
}

#[test]
fn recit_tells_the_life_the_family_and_the_ancestors() {
    let pages = pages_of(Theme::Recit);
    says_the_same_facts(&pages);
    let life = &pages[0];
    for text in [
        "The people Anderson Garner von Zieliński Sr",
        "Lewis Anderson Garner von Zieliński Sr is born in Great Falls on",
        "He is the son of Robert Garner and Phoebe Zieliński.",
        "Eight children are born of this union. i Eugene Garner 1895 – 1984 ii Jesse Garner 1876 – 1929",
        "viii Elizabeth Garner Born in 1883",
        "at the age of 56.",
    ] {
        assert!(life.contains(text), "{text}: {life}");
    }
    // The sheet names the page of the family, and the family is on it.
    let family = page_saying(
        &pages,
        "The families Anderson Garner von Zieliński Sr 1855 – 1911 & Luella Martel 1852 – 1921",
    );
    assert!(
        life.contains(&format!(
            "Anderson marries Luella Martel (p. {family}) in Paragould on"
        )),
        "{life}"
    );
    let page = &pages[family - 1];
    for text in [
        "Luella is born in Eureka on January 23, 1852. She is the daughter of Henry Martel and Ruth Hébert.",
        "They marry in Paragould on April 1, 1875.",
        "Luella dies in Myrtle Beach on April 28, 1921.",
        "8 children i Eugene Garner born in Portsmouth on December 1, 1895 ; dead in Twin Falls on March 1, 1984 ; spouse: Frances Lucille (Babe) Reed",
    ] {
        assert!(page.contains(text), "{text}: {page}");
    }
    let last = &pages[pages.len() - 1];
    assert!(
        last.contains("1 Anderson Garner von Zieliński Sr 1855 – 1911, p. 1"),
        "{last}"
    );
}

#[test]
fn lignees_lists_the_life_the_family_and_the_ancestors() {
    let pages = pages_of(Theme::Lignees);
    says_the_same_facts(&pages);
    let life = &pages[0];
    for text in [
        "First names Lewis Anderson",
        "Born June 21, 1855, Great Falls Died June 28, 1911, Twin Falls, at the age of 56",
        "1855 Birth Great Falls 1875 Marriage Paragould 1876 Jesse Son 1878 Raymond Son 1880 Jennie Daughter 1882 Walter Son",
        "Parents Robert Garner 1827 – 1916 Phoebe Zieliński 1827 – 1882",
    ] {
        assert!(life.contains(text), "{text}: {life}");
    }
    // The sheet names the page of the family, and the family is on it.
    let family = page_saying(&pages, "Garner von Zieliński – Martel Their parents");
    assert!(
        life.contains(&format!(
            "Luella Martel Married on April 1, 1875, page {family}"
        )),
        "{life}"
    );
    let page = &pages[family - 1];
    for text in [
        "Their parents Robert Garner 1827 – 1916 Phoebe Zieliński 1827 – 1882 Henry Martel 1805 – 1902 Ruth Hébert – 1843",
        "Luella Martel Born January 23, 1852, Eureka Died April 28, 1921, Myrtle Beach",
        "Jennie Garner Birth : September 11, 1880, Paragould, Greene, AR, USA",
    ] {
        assert!(page.contains(text), "{text}: {page}");
    }
    let last = &pages[pages.len() - 1];
    assert!(
        last.contains("1 Anderson Garner von Zieliński Sr 1855 – 1911, page 1"),
        "{last}"
    );
}
