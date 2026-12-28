//! The model of the books of the Reports section, without GPUI: the books of `books.xml`, the items of the one on screen, and the making of its document. Port of what gramps/gui/plug/report/_bookdialog.py does around `gramps/gen/plug/report/_book.py` (`saga_reports::report::book`): `BookSelector` (the available items, the items of the book with their subject, adding, moving, setting up and removing one, saving the book), `_initialize_options`, `BookItemDialog` (through [`ReportForm::of_item`]) and `BookDialog` (through `saga_reports::report::run::write_book_file`).
//!
//! Deviations (`port/notes.md`, M8, book editor): the books are saved at each change; the people of a saved book are never replaced; only the reports Saga can put in a book are offered; a `books.xml` that cannot be read whole is copied before it is written again.

use saga_reports::docgen::DocFormat;
use std::path::{Path, PathBuf};

use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::family::Family;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;
use saga_reports::menu::OptionKind;
use saga_reports::registry::{self, PluginData};
use saga_reports::report::book::{Book, BookItem, BookList, book_item};
use saga_reports::report::constants::CATEGORY_TEXT;
use saga_reports::report::run;
use saga_reports::report::subject::subject;
use saga_reports::themed::{BookLook, Surroundings};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::places::osm_map::{self, TileId};
use crate::reports::model::{self as reports, Active, ExportChoice, ReportForm};

/// The file of the books, in the user data directory.
pub fn books_file() -> String {
    Path::new(&saga_calc::config::user_dirs().user_data)
        .join("books.xml")
        .to_string_lossy()
        .into_owned()
}

/// `draw_avail_list`: the reports a book can take, by name. Gramps lists the drawn reports too; Saga cannot put them in a book yet.
pub fn available() -> Vec<&'static PluginData> {
    let mut items: Vec<_> = registry::get_reg_bookitems()
        .into_iter()
        .filter(|p| p.implemented() && p.category == CATEGORY_TEXT)
        .collect();
    items.sort_by_key(|p| p.name());
    items
}

/// The item of a report as the book list reads it: with the last values of `options_file`, or none when that file cannot be read, so that it does not hide the books.
fn make_item(db: &DbGeneric, id: &str, options_file: &str) -> Option<BookItem> {
    book_item(db, id, options_file).or_else(|| book_item(db, id, ""))
}

/// `on_add_clicked`: a new item, with the last values of its report. `_initialize_options`: a person or a family that is not in the tree gives way to the active one.
pub fn new_item(db: &DbGeneric, id: &str, active: &Active, options_file: &str) -> Option<BookItem> {
    let mut item = make_item(db, id, options_file)?;
    item.apply_options();
    let menu = &mut item.option_class.menu;
    for name in menu.get_all_option_names() {
        let Some(option) = menu.get_option_by_name(&name) else {
            continue;
        };
        let gid = option.get_value().py_str();
        let gid = match option.kind {
            OptionKind::Person if !has_person(db, &gid) => {
                reports::person_option_value(db, active, "")
            }
            OptionKind::Family if !has_family(db, &gid) => {
                reports::family_option_value(db, active, "")
            }
            _ => None,
        };
        if let Some(gid) = gid {
            menu.set_value(&name, PyValue::Str(gid));
        }
    }
    item.option_class.parse_user_options();
    let options = item.option_class.options_dict.clone();
    item.update_options(&options);
    Some(item)
}

/// Everything a book about a person's family is made of: its name, then its pages, each set on the right people.
///
/// The title page; the table of contents; the person's own sheet; the family sheets of their couples, of their parents and of their grandparents; when their parents are known, the list of all the ancestors by birth, then the five nearest generations told; their descendants told; who is who around them; the birthdays of the people they share an ancestor with; the index. A page that would be empty is left out. The options are the defaults of the reports, not the last ones used, which may be about other people.
pub fn family_book(db: &DbGeneric, gid: &str) -> Option<(String, Vec<BookItem>)> {
    let person = db.get_person_from_saga_id(gid).ok().flatten()?;
    let family = |handle: Option<&Handle>| db.get_family_from_handle(handle?).ok();
    let parents = |handle: Option<&Handle>| {
        let person = db.get_person_from_handle(handle?).ok()?;
        family(person.get_main_parents_family_handle())
    };
    let couples: Vec<Family> = person
        .get_family_handle_list()
        .iter()
        .filter_map(|h| family(Some(h)))
        .collect();
    let above = family(person.get_main_parents_family_handle());
    let grandparents = above.iter().flat_map(|f| {
        [
            parents(f.get_father_handle()),
            parents(f.get_mother_handle()),
        ]
    });
    let grandparents: Vec<Family> = grandparents.flatten().collect();
    let has_ancestors = above
        .as_ref()
        .is_some_and(|f| f.get_father_handle().is_some() || f.get_mother_handle().is_some());
    // The list of the ancestors follows the parents by birth only (`ancestorreport`).
    let by_birth = above.as_ref().is_some_and(|f| {
        let own = f.get_child_ref_list().iter();
        own.filter(|c| c.get_reference_handle() == person.handle.as_ref())
            .any(|c| {
                let birth = ChildRefType::BIRTH;
                f.get_father_handle().is_some() && c.get_father_relation().value() == birth
                    || f.get_mother_handle().is_some() && c.get_mother_relation().value() == birth
            })
    });
    let has_children = couples.iter().any(|f| !f.get_child_ref_list().is_empty());
    let has_family = above.is_some() || !couples.is_empty();

    let name = person.get_primary_name();
    let surname = name.get_surname();
    let full = name.get_regular_name();
    let title = if surname.is_empty() {
        full.clone()
    } else {
        tr("The %s family").replacen("%s", &surname, 1)
    };
    let around = tr("Around %s").replacen("%s", &full, 1);
    let picture = |media: &[MediaRef]| {
        let open = media.iter().filter(|m| !m.get_privacy());
        let objects = open.filter_map(|m| db.get_media_from_handle(m.get_reference_handle()?).ok());
        objects
            .filter(|m| !m.get_privacy() && m.get_mime_type().starts_with("image"))
            .find_map(|m| m.get_saga_id().cloned())
    };
    let cover = couples
        .iter()
        .find_map(|f| picture(f.get_media_list()))
        .or_else(|| picture(person.get_media_list()))
        .unwrap_or_default();

    let text = |value: &str| PyValue::Str(value.to_owned());
    let page = |id: &str, options: Vec<(&str, PyValue)>| {
        let mut item = book_item(db, id, "")?;
        let options = options.into_iter().map(|(k, v)| (k.to_owned(), v));
        item.update_options(&options.collect());
        item.apply_options();
        Some(item)
    };
    let about = |id: &str| page(id, vec![("pid", text(gid))]);
    let mut items = vec![
        page(
            "simple_book_title",
            vec![
                ("title", text(&title)),
                ("subtitle", text(&around)),
                ("imgid", text(&cover)),
            ],
        ),
        page("table_of_contents", Vec::new()),
        about("indiv_complete"),
    ];
    let mut shown = Vec::new();
    for family in couples.iter().chain(&above).chain(&grandparents) {
        let Some(id) = family.get_saga_id().filter(|id| !shown.contains(id)) else {
            continue;
        };
        shown.push(id);
        items.push(page("family_group", vec![("family_id", text(id))]));
    }
    if by_birth {
        items.push(about("ancestor_report"));
    }
    if has_ancestors {
        let near = vec![("pid", text(gid)), ("gen", PyValue::Int(5))];
        items.push(page("det_ancestor_report", near));
    }
    if has_children {
        items.push(about("det_descendant_report"));
    }
    if has_family {
        items.push(about("kinship_report"));
        // The last of Gramps' filters around a person: "People with common ancestor with %s".
        let kin = vec![("pid", text(gid)), ("filter", PyValue::Int(4))];
        items.push(page("birthday_report", kin));
    }
    items.push(page("alphabetical_index", Vec::new()));
    Some((title, items.into_iter().flatten().collect()))
}

fn has_person(db: &DbGeneric, gid: &str) -> bool {
    matches!(db.get_person_from_saga_id(gid), Ok(Some(_)))
}

fn has_family(db: &DbGeneric, gid: &str) -> bool {
    matches!(db.get_family_from_saga_id(gid), Ok(Some(_)))
}

/// An item of a book as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The report's name in the registry.
    pub id: String,
    pub name: String,
    pub subject: String,
    /// What stops the item: a report Saga cannot put in a book, or people who are not in the tree.
    pub warning: Option<String>,
}

/// The row of an item (`book_model`).
pub fn row(db: &DbGeneric, item: &BookItem) -> Row {
    let warning = if run::item_writer(item).is_none() {
        Some(tr("Saga cannot put this report in a book yet."))
    } else {
        let menu = &item.option_class.menu;
        let missing: Vec<String> = menu
            .get_all_option_names()
            .iter()
            .filter_map(|name| {
                let option = menu.get_option_by_name(name)?;
                let gid = option.get_value().py_str();
                let there = match option.kind {
                    OptionKind::Person => has_person(db, &gid),
                    OptionKind::Family => has_family(db, &gid),
                    _ => true,
                };
                (!there && !gid.is_empty()).then_some(gid)
            })
            .collect();
        (!missing.is_empty())
            .then(|| tr("Not in this tree: %s").replacen("%s", &missing.join(", "), 1))
    };
    Row {
        id: item.get_name().to_owned(),
        name: item.get_translated_name().to_owned(),
        subject: subject(db, item),
        warning,
    }
}

/// The books of a `books.xml` file.
pub struct Books {
    pub list: BookList,
    /// The file could not be read whole: it is copied before it is written again.
    damaged: bool,
    /// The copy made of a damaged file.
    pub copy: Option<PathBuf>,
}

impl Books {
    /// The books of `file`; those after an error are left out, as Gramps leaves them out, and [`Books::damaged`] says so.
    pub fn open(db: &DbGeneric, file: &str, options_file: &str) -> Books {
        let mut list = BookList::empty(file);
        let damaged = match std::fs::read_to_string(file) {
            Ok(text) => {
                let read = list.parse_text(&text, &|id| make_item(db, id, options_file));
                read.is_err() || !list.is_whole()
            }
            Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        };
        for name in list.get_book_names() {
            for item in list
                .get_book_mut(&name)
                .into_iter()
                .flat_map(Book::get_item_list_mut)
            {
                item.apply_options();
            }
        }
        Books {
            list,
            damaged,
            copy: None,
        }
    }

    /// Whether books of the file could not be read.
    pub fn damaged(&self) -> bool {
        self.damaged
    }

    /// Write the file. A file that could not be read whole is first copied beside itself, under a free name.
    pub fn save(&mut self) -> std::io::Result<()> {
        if self.damaged {
            let copy = (1..)
                .map(|i| PathBuf::from(format!("{}.{i}.bak", self.list.file)))
                .find(|path| !path.exists())
                .unwrap_or_default();
            std::fs::copy(&self.list.file, &copy)?;
            self.copy = Some(copy);
            self.damaged = false;
        }
        self.list.save()
    }

    /// A new empty book in the first theme, under a name no other book has: "New Book", "New Book 2"…
    pub fn add_book(&mut self) -> String {
        let name = self.free_name(&tr("New Book"));
        let mut book = Book::new();
        book.set_name(&name);
        book.look = Some(BookLook::default());
        self.list.set_book(&name, book);
        name
    }

    /// `base`, or with a number the first name no book has.
    pub fn free_name(&self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut number = 2;
        while self.list.get_book(&name).is_some() {
            name = format!("{base} {number}");
            number += 1;
        }
        name
    }

    /// Give a book another name: the name it has now, or why it cannot take this one (`on_save_clicked` asks whether to replace the other book; Saga never replaces it).
    pub fn rename(&mut self, name: &str, new: &str) -> Result<String, Failure> {
        let new: String = new.trim().chars().filter(|c| !c.is_control()).collect();
        if new.is_empty() {
            return Err(tr("A book needs a name.").into());
        }
        if new == name {
            return Ok(new);
        }
        if self.list.get_book(&new).is_some() {
            return Err(tr("Another book has this name.").into());
        }
        if let Some(mut book) = self.list.take_book(name) {
            book.set_name(&new);
            self.list.set_book(&new, book);
        }
        Ok(new)
    }

    /// The text of a book list with this book only, for the work done away from the window.
    fn alone(&mut self, name: &str) -> Option<String> {
        let mut one = BookList::empty("");
        one.set_book(name, self.list.take_book(name)?);
        let text = one.to_xml();
        self.list.set_book(name, one.take_book(name)?);
        Some(text)
    }

    /// The making of a book, to be run away from the window on the tree read again.
    pub fn job(&mut self, name: &str, choice: &ExportChoice, options_file: &str) -> Option<Job> {
        Some(Job {
            name: name.to_owned(),
            text: self.alone(name)?,
            choice: choice.clone(),
            options_file: options_file.to_owned(),
        })
    }
}

/// A book to write: see [`Books::job`].
pub struct Job {
    name: String,
    text: String,
    choice: ExportChoice,
    options_file: String,
}

impl Job {
    /// `BookDialog.make_document` and `make_book`: the book written to `filename` in PDF. The error names the report that failed, then gives its messages.
    pub fn write(&self, tree_path: &Path, filename: &str) -> Result<(), Failure> {
        let db = DbGeneric::load(tree_path, true)?;
        let mut list = BookList::empty("");
        list.parse_text(&self.text, &|id| make_item(&db, id, &self.options_file))?;
        let mut book = list
            .take_book(&self.name)
            .ok_or_else(|| tr("This book cannot be made on this tree."))?;
        let paper = reports::paper_choice(
            &self.choice,
            &book.get_margins().unwrap_or_else(|| vec![2.54; 4]),
        );
        let tiles = osm_map::default_cache();
        let around = Surroundings {
            word: &saga_usecases::i18n::word_in,
            tile: &|z, x, y| osm_map::fetch(&tiles, TileId { z, x, y }),
        };
        run::write_book_file(
            &db,
            &mut book,
            self.choice.format,
            &paper,
            &around,
            filename,
        )
        .map_err(|failure| {
            let messages = reports::joined(failure.messages);
            match failure.item {
                Some(item) => format!(
                    "{}\n{messages}",
                    tr("Failed to make '%s' report.").replacen("%s", &item, 1)
                ),
                None => messages,
            }
            .into()
        })
    }
}

/// The paper and orientation a book is exported on: those it keeps, else A4 upright.
pub fn export_choice(book: &Book) -> ExportChoice {
    let known = |name: &&str| {
        saga_reports::report::paper::paper_sizes()
            .iter()
            .any(|p| p.get_name() == *name && p.get_width() > 0.0)
    };
    ExportChoice {
        format: DocFormat::Pdf,
        paper: book
            .get_paper_name()
            .filter(known)
            .unwrap_or(reports::PAPERS[0])
            .to_owned(),
        orientation: book
            .get_orientation()
            .unwrap_or(saga_reports::docgen::PAPER_PORTRAIT),
        mosaic: None,
    }
}

/// Whether a book was made with another tree than `db`: the IDs it keeps may be those of other people (`open_book`).
pub fn of_another_tree(db: &DbGeneric, book: &Book) -> bool {
    !book.get_dbname().is_empty() && book.get_dbname() != tree_name(db)
}

/// `get_save_path`, which a book keeps as its database.
pub fn tree_name(db: &DbGeneric) -> String {
    db.get_save_path()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The options of an item, changed on its form, given to the item (`BookItemDialog.on_ok_clicked`).
pub fn take_values(item: &mut BookItem, form: &mut ReportForm) {
    item.update_options(&form.values().into_iter().collect());
    item.apply_options();
}
