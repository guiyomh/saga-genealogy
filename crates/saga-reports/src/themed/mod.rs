//! The themes of the books: Album, Récit and Lignées, three looks for the pages of a book in PDF.
//!
//! Saga's own (`port/notes.md`, M8), from the pages the user chose on 2026-12-24: Gramps writes a book as its reports one after the other. Each report still does its work, with its options, its filter and its language, into a document that keeps what it writes ([`record`]); [`model`] reads from it what each page shows, with the people's photographs and dates ([`people`]); and each theme lays the pages out ([`album`], [`recit`], [`lignees`]) as boxes (`saga_chart::boxes`). The book is laid out several times, until the numbers of the pages it prints (the table of contents, the index, "page 23") are those the pages have.

mod album;
mod kit;
mod layout;
mod lignees;
pub mod model;
pub mod people;
mod recit;
pub mod record;
mod told;
mod transcript;
pub mod words;

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use saga_calc::pyvalue::PyValue;
use saga_calc::sagalocale::{SagaLocale, saga_locale};
use saga_chart::boxes::paginate;
use saga_chart::page::{Layer, Page as ChartPage, Transform};
use saga_chart::pdf;
use saga_date::date::Date;
use saga_db::DbGeneric;

use self::kit::{Cx, Icon, Mention};
use self::model::Page;
use self::people::{People, Person, Photos};
use self::words::Words;

use crate::docgen::PaperStyle;
use crate::report::ReportError;
use crate::report::book::{Book, BookError, BookItem, WriteItem};
use crate::report::reportbase::{
    locale_date_displayer, locale_date_formats, report_locale, tree_name_formats,
};
use crate::report::stdoptions::{
    DEFAULT_TRANSLATION_STR, config_date_format, with_report_database,
};

/// A4 at 96 pixels to the inch: the size the pages were drawn at.
const WIDTH: f32 = 794.0;
const HEIGHT: f32 = 1123.0;

/// The look of a book's pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// Photographs first.
    #[default]
    Album,
    /// A book to read.
    Recit,
    /// The family drawn.
    Lignees,
}

impl Theme {
    pub const ALL: [Theme; 3] = [Theme::Album, Theme::Recit, Theme::Lignees];

    /// The name of the theme in `books.xml`.
    pub fn id(self) -> &'static str {
        match self {
            Theme::Album => "album",
            Theme::Recit => "recit",
            Theme::Lignees => "lignees",
        }
    }

    /// How the theme lays out each kind of page.
    fn layout(self) -> &'static dyn layout::Layout {
        match self {
            Theme::Album => &album::Album,
            Theme::Recit => &recit::Recit,
            Theme::Lignees => &lignees::Lignees,
        }
    }

    pub fn from_id(id: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.id() == id)
    }
}

/// Whether the sheet of a person shows the images of their records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Records {
    #[default]
    None,
    /// Several on a page.
    Together,
    /// Each on a page of its own, large enough to be read.
    PagePerRecord,
}

impl Records {
    pub const ALL: [Records; 3] = [Records::None, Records::Together, Records::PagePerRecord];

    pub fn id(self) -> &'static str {
        match self {
            Records::None => "none",
            Records::Together => "together",
            Records::PagePerRecord => "page",
        }
    }

    pub fn from_id(id: &str) -> Records {
        let known = Records::ALL.into_iter().find(|r| r.id() == id);
        known.unwrap_or_default()
    }
}

/// How a book looks: its theme, and what the sheets of its people show besides their life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BookLook {
    pub theme: Theme,
    /// A map of the places of a person's life.
    pub map: bool,
    pub records: Records,
}

/// What the pages need from the application: Saga's words in the language of a report, and the tiles of the maps.
pub struct Surroundings<'a> {
    /// The translation of one of Saga's texts, into the language of a locale code.
    pub word: &'a dyn Fn(&str, &str) -> String,
    /// The image file of a tile of OpenStreetMap: zoom, column and row.
    pub tile: &'a dyn Fn(u8, u32, u32) -> Option<PathBuf>,
}

/// The part of a book one of its items makes, as the table of contents gives it.
#[derive(Debug, Clone, Default)]
pub struct Chapter {
    pub title: String,
    pub detail: String,
    pub icon: Icon,
    pub person: Option<Rc<Person>>,
    /// The mark of its first page.
    pub mark: String,
    /// The people or the families it goes through, each with its mark.
    pub parts: Vec<(String, Option<Rc<Person>>, String)>,
}

/// An item of the book, read.
struct Part {
    code: String,
    pages: Vec<Page>,
    chapter: Option<Chapter>,
}

/// Write `book`, whose options are applied, into the PDF file `filename`.
pub fn write(
    database: &DbGeneric,
    book: &mut Book,
    look: BookLook,
    paper: &PaperStyle,
    write_of: &dyn Fn(&BookItem) -> Option<&'static WriteItem>,
    around: &Surroundings,
    filename: &str,
) -> Result<(), BookError> {
    let pages = compose(database, book, look, paper, write_of, around)?;
    let failed = |error: &dyn std::fmt::Display| BookError {
        item: String::new(),
        error: ReportError::new(&error.to_string(), ""),
    };
    let bytes = pdf::write_linked(&pages, &[]).map_err(|error| failed(&error))?;
    std::fs::write(filename, bytes).map_err(|error| failed(&error))
}

/// The pages of `book`, whose options are applied, in the theme of `look`: what [`write`] puts in the file.
pub fn compose(
    database: &DbGeneric,
    book: &mut Book,
    look: BookLook,
    paper: &PaperStyle,
    write_of: &dyn Fn(&BookItem) -> Option<&'static WriteItem>,
    around: &Surroundings,
) -> Result<Vec<ChartPage>, BookError> {
    let photos = Photos::default();
    let mut parts = Vec::new();
    for item in book.get_item_list_mut() {
        parts.push(read(
            database, item, look, paper, write_of, around, &photos,
        )?);
    }
    number_chapters(&mut parts);
    let title = parts.iter().flat_map(|p| &p.pages).find_map(|p| match p {
        Page::Cover { title, .. } if !title.is_empty() => Some(title.clone()),
        _ => None,
    });
    let title = title.unwrap_or_else(|| book.get_name().to_owned());
    Ok(lay_out(&parts, &title, look, paper, around))
}

/// The option values a themed page needs, in the place of the ones nobody chose: "first name, surname", and the dates in words. A format the user set is kept.
fn chosen(item: &BookItem, language: &str) -> Vec<(&'static str, PyValue)> {
    let menu = &item.option_class.menu;
    let value = |name: &str| menu.get_option_by_name(name)?.get_value().as_int();
    let mut set = Vec::new();
    if matches!(value("name_format"), Some(0 | 1)) {
        set.push(("name_format", PyValue::Int(2)));
    }
    if matches!(value("date_format"), Some(0 | 1)) && config_date_format() == 0 {
        let locale = report_locale(language, &[], 0).locale;
        set.push(("date_format", PyValue::Int(long_dates(&locale) as i64 + 1)));
    }
    set
}

/// The date format that writes the month in full, in the order of the language.
fn long_dates(locale: &SagaLocale) -> usize {
    let date = Date::from_ymd(1955, 3, 12);
    let count = locale_date_formats(locale).len();
    let texts: Vec<String> = (0..count)
        .map(|i| locale_date_displayer(locale, i).display(&date))
        .collect();
    let month = locale_date_displayer(locale, 0).base().ds.long_months[3].to_string();
    let named = |text: &String| text.contains(&month);
    let english = locale.lang.starts_with("en") || locale.lang.starts_with('C');
    let day_first = |text: &String| text.starts_with("12") != english;
    texts
        .iter()
        .position(|t| named(t) && day_first(t))
        .or_else(|| texts.iter().position(named))
        .unwrap_or(0)
}

fn read(
    database: &DbGeneric,
    item: &mut BookItem,
    look: BookLook,
    paper: &PaperStyle,
    write_of: &dyn Fn(&BookItem) -> Option<&'static WriteItem>,
    around: &Surroundings,
    photos: &Photos,
) -> Result<Part, BookError> {
    let name = item.get_translated_name().to_owned();
    let fail = |error: ReportError| BookError {
        item: name.clone(),
        error,
    };
    let write = write_of(item).ok_or_else(|| {
        fail(ReportError::new(
            "Saga cannot put this report in a book yet.",
            "",
        ))
    })?;
    let class = item.reportclass;
    let language = item
        .option_class
        .menu
        .get_option_by_name("trans")
        .map_or_else(
            || DEFAULT_TRANSLATION_STR.to_owned(),
            |o| o.get_value().py_str(),
        );
    let name_formats = tree_name_formats(&database.name_formats);
    let set = chosen(item, &language);
    let menu = &mut item.option_class.menu;
    let mut before = Vec::new();
    for (name, value) in set {
        if let Some(option) = menu.get_option_by_name(name) {
            before.push((name, option.get_value().clone()));
            menu.set_value(name, value);
        }
    }
    let int = |name: &str| menu.get_option_by_name(name)?.get_value().as_int();
    let plain_names = int("name_format").is_none_or(|f| f == 2);
    let mut locale = report_locale(&language, &name_formats, int("name_format").unwrap_or(2));
    let format = match int("date_format") {
        Some(f) if f > 0 => (f - 1) as usize,
        _ if config_date_format() == 0 => long_dates(&locale.locale),
        _ => config_date_format().max(0) as usize,
    };
    locale.ldd = locale_date_displayer(&locale.locale, format);
    let mut doc = record::Recorder::new(&Default::default(), Some(paper.clone()));
    let done = write(database, menu, &name_formats, &mut doc);
    let code = locale.locale.language.first().cloned().unwrap_or_default();
    let words = Words {
        code: &code,
        word: around.word,
    };
    let place_format = int("place_format").unwrap_or(-1);
    let pages = with_report_database(database, menu, Some(&locale.locale), &mut |db| {
        let people = People::new(db, &locale, plain_names, place_format, photos);
        let reader = model::Reader {
            people: &people,
            words,
            map: look.map,
            records: look.records != Records::None,
        };
        reader.pages(class, &doc.blocks, menu)
    });
    let chapter = chapter(&pages, &words, look.theme);
    for (name, value) in before {
        menu.set_value(name, value);
    }
    done.map_err(fail)?;
    Ok(Part {
        code,
        pages,
        chapter,
    })
}

fn couple(family: &model::Family, words: &Words) -> String {
    let names: Vec<&str> = family
        .partners
        .iter()
        .map(|p| p.person.name.as_str())
        .collect();
    names.join(&format!(" {} ", words.t("and")))
}

/// What the table of contents says of an item; `None` for the cover and the table itself.
fn chapter(pages: &[Page], words: &Words, theme: Theme) -> Option<Chapter> {
    let first = pages.first()?;
    if matches!(first, Page::Cover { .. } | Page::Contents) {
        return None;
    }
    let (title, detail, icon, person) = heading(first, words, theme);
    let mut chapter = Chapter {
        title,
        detail,
        icon,
        person,
        ..Chapter::default()
    };
    if pages.len() > 1 {
        chapter.person = None;
        for page in pages {
            match page {
                Page::Life(life) => {
                    let mark = format!("s:{}", life.person.handle);
                    let person = life.person.clone();
                    chapter
                        .parts
                        .push((person.name.clone(), Some(person), mark));
                }
                Page::Family(family) => {
                    let person = family.partners.first().map(|p| p.person.clone());
                    let handle = person.as_ref().map_or("", |p| p.handle.as_str());
                    let mark = format!("f:{handle}");
                    chapter.parts.push((couple(family, words), person, mark));
                }
                _ => {}
            }
        }
        if matches!(first, Page::Life(_)) {
            chapter.title = words.t("The people");
            chapter.detail = words.count("One person", "%s people", pages.len());
        } else {
            chapter.title = words.t("The families");
            chapter.detail = words.count("One couple", "%s couples", pages.len());
        }
    }
    Some(chapter)
}

/// The title of a page, the line under it, its drawing and the person it starts from.
fn heading(page: &Page, words: &Words, theme: Theme) -> (String, String, Icon, Option<Rc<Person>>) {
    // What each theme calls some of the pages.
    let own = |album: &'static str, recit: &'static str, lignees: &'static str| match theme {
        Theme::Album => album,
        Theme::Recit => recit,
        Theme::Lignees => lignees,
    };
    let generations = |n: usize| words.count("One generation", "%s generations", n);
    let up = |of: &Person| words.with("The ancestors of %s", &of.first);
    let down = |of: &Person| words.with("The descendants of %s", &of.first);
    match page {
        Page::Cover { title, .. } => (title.clone(), String::new(), Icon::Page, None),
        Page::Contents => (
            words.t(own("Contents", "The chapters", "Contents")),
            String::new(),
            Icon::Index,
            None,
        ),
        Page::Index => (
            words.t(own("Index", "Index of the names", "Index")),
            words.t("Every name in the book"),
            Icon::Index,
            None,
        ),
        Page::Text { title, .. } | Page::Plain { title, .. } => {
            (title.clone(), String::new(), Icon::Page, None)
        }
        Page::Life(life) => (
            life.person.name.clone(),
            if life.relation.is_empty() {
                life.person.years()
            } else {
                life.relation.clone()
            },
            Icon::Person,
            Some(life.person.clone()),
        ),
        Page::Family(family) => (
            couple(family, words),
            words.count("One child", "%s children", family.children.len()),
            Icon::Family,
            family.partners.first().map(|p| p.person.clone()),
        ),
        Page::Numbered { of, .. } => (
            up(of),
            words.t("Numbered by the Sosa-Stradonitz method"),
            Icon::Tree,
            Some(of.clone()),
        ),
        Page::Detailed {
            of,
            up: is_up,
            groups,
            ..
        } => (
            if *is_up { up(of) } else { down(of) },
            generations(groups.len()),
            Icon::Tree,
            Some(of.clone()),
        ),
        Page::Tree { of, rows } => (
            down(of),
            words.with(
                "%s at a glance",
                &generations(rows.iter().map(|r| r.level + 1).max().unwrap_or(1)),
            ),
            Icon::Tree,
            Some(of.clone()),
        ),
        Page::Kinship { of, .. } => (
            words.with("The kin of %s", &of.first),
            words.with("Who is who around %s", &of.first),
            Icon::Family,
            Some(of.clone()),
        ),
        Page::Calendar { months, .. } => {
            let mut kinds = [false; 3];
            for a in months.iter().flat_map(|m| &m.1) {
                match a.kind {
                    model::Kind::Birth => kinds[0] = true,
                    model::Kind::Wedding => kinds[1] = true,
                    model::Kind::Death => kinds[2] = true,
                    model::Kind::Holiday => {}
                }
            }
            let named = ["Births", "Weddings", "Deaths"]
                .iter()
                .zip(kinds)
                .filter(|(_, there)| *there)
                .map(|(name, _)| words.t(name))
                .collect::<Vec<_>>();
            let detail = words.with("%s, month by month", &named.join(", "));
            (
                words.t(own(
                    "The anniversaries",
                    "The family almanac",
                    "The anniversaries",
                )),
                detail,
                Icon::Calendar,
                None,
            )
        }
        Page::Counts { of, rows, .. } => {
            let above = rows.get(1..).unwrap_or_default();
            let known: usize = above.iter().map(|r| r.1).sum();
            let possible = above.iter().fold(0usize, |n, r| n.saturating_add(r.2));
            let title = match theme {
                Theme::Lignees => words.fill(
                    "%s ancestors of %s|count",
                    &[&known.to_string(), &possible.to_string()],
                ),
                _ => words.t("How many ancestors?"),
            };
            (
                title,
                words.with("The known ancestors of %s, by generation", &of.first),
                Icon::Figures,
                Some(of.clone()),
            )
        }
        Page::Ends { of, .. } => (
            words.t("Where the trail ends"),
            words.with("The ancestors of %s whose parents are not known", &of.first),
            Icon::Tree,
            Some(of.clone()),
        ),
        Page::Places(places) => match &places[..] {
            [place] => (place.name.clone(), place.region.clone(), Icon::Place, None),
            _ => (
                words.t("The places"),
                words.count("One place", "%s places", places.len()),
                Icon::Place,
                None,
            ),
        },
        Page::Records { subtitle, .. } => (
            words.t("The records of the family"),
            subtitle.clone(),
            Icon::Figures,
            None,
        ),
        Page::Notes(_) => (
            words.t(own("The notes", "Notes and memories", "The notes")),
            words.t("And what they speak of"),
            Icon::Page,
            None,
        ),
        Page::Tag { name, grids } => {
            let count = grids.iter().map(|g| g.rows.len()).sum();
            let detail = words.count("One item has this tag", "%s items have this tag", count);
            (name.clone(), detail, Icon::Tag, None)
        }
        Page::Summary { .. } => (
            words.t(own(
                "The tree in figures",
                "The family in figures",
                "The tree in figures",
            )),
            String::new(),
            Icon::Figures,
            None,
        ),
    }
}

fn number_chapters(parts: &mut [Part]) {
    for (i, part) in parts.iter_mut().enumerate() {
        if let Some(chapter) = &mut part.chapter {
            chapter.mark = format!("t:{i}");
        }
    }
}

/// The index, in the order of the interface's language. `names` holds each name and its years, with the pages.
fn mentions(names: HashMap<String, Vec<usize>>) -> Vec<Mention> {
    let split = |mark: &str| {
        let (name, years) = mark.split_once('|').unwrap_or((mark, ""));
        (name.to_owned(), years.to_owned())
    };
    let mut same: HashMap<String, usize> = HashMap::new();
    for mark in names.keys() {
        *same.entry(split(mark).0).or_default() += 1;
    }
    let mut index: Vec<Mention> = names
        .into_iter()
        .map(|(mark, pages)| {
            let (name, years) = split(&mark);
            let years = Some(years).filter(|y| same[&name] > 1 && !y.is_empty());
            Mention { name, years, pages }
        })
        .collect();
    let order = saga_locale();
    index.sort_by_cached_key(|m| (order.sort_key(&m.name), m.name.clone(), m.years.clone()));
    index
}

/// The pages of the book, laid out until the numbers they print are their own.
fn lay_out(
    parts: &[Part],
    title: &str,
    look: BookLook,
    paper: &PaperStyle,
    around: &Surroundings,
) -> Vec<ChartPage> {
    let size = paper.get_size();
    // Centimetres.
    let (wide, tall) = (
        size.get_width() as f32 * 10.0,
        size.get_height() as f32 * 10.0,
    );
    let scale = (wide / WIDTH).min(tall / HEIGHT);
    let (width, height) = (wide / scale, tall / scale);
    let chapters: Vec<Chapter> = parts.iter().filter_map(|p| p.chapter.clone()).collect();
    let mut marks: HashMap<String, usize> = HashMap::new();
    let mut index: Vec<Mention> = Vec::new();
    let mut pages = Vec::new();
    // Each layout prints the numbers of the one before: two are enough most of the time.
    for _ in 0..5 {
        let mut sheets = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let cx = Cx {
                words: Words {
                    code: &part.code,
                    word: around.word,
                },
                book: title,
                look,
                width,
                height,
                chapters: &chapters,
                marks: &marks,
                index: &index,
                tile: around.tile,
            };
            let mut first = true;
            for page in &part.pages {
                let mut made = layout::sheets(look.theme.layout(), page, &cx);
                if first && let Some(node) = made.first_mut().and_then(|s| s.body.first_mut()) {
                    *node = node.clone().mark(format!("t:{i}"));
                    first = false;
                }
                sheets.append(&mut made);
            }
        }
        let (laid, found) = paginate(&sheets, width, height);
        pages = laid;
        let mut now: HashMap<String, usize> = HashMap::new();
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (mark, page) in found {
            if let Some(key) = mark.strip_prefix("i:") {
                let pages = names.entry(key.to_owned()).or_default();
                if !pages.contains(&page) {
                    pages.push(page);
                }
            } else {
                now.entry(mark).or_insert(page);
            }
        }
        let sorted = mentions(names);
        let settled = now == marks && sorted == index;
        marks = now;
        index = sorted;
        if settled {
            break;
        }
    }
    pages
        .into_iter()
        .map(|items| ChartPage {
            width: wide,
            height: tall,
            layers: vec![Layer {
                transform: Transform {
                    scale,
                    tx: 0.0,
                    ty: 0.0,
                },
                clip: None,
                items: items.into(),
            }],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_long_date_format_follows_the_order_of_the_language() {
        let text = |language: &str| {
            let locale = report_locale(language, &[], 0).locale;
            let format = long_dates(&locale);
            locale_date_displayer(&locale, format).display(&Date::from_ymd(1955, 3, 12))
        };
        assert_eq!(text("fr"), "12 mars 1955");
        assert_eq!(text("en"), "March 12, 1955");
    }
}
