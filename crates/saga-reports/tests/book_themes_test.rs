//! The themes of the books (`saga_reports::themed`), Saga's own: what a book keeps of its look.

use saga_reports::report::book::{Book, BookList};
use saga_reports::themed::{BookLook, Records, Theme};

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
