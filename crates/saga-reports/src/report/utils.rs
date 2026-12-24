//! Port of gramps/gen/plug/report/utils.py.
//!
//! Deviations (`port/notes.md`, M8): `insert_image` takes the media's full path, which the caller computes with `saga_db::file::media_path_full` (it needs the `DbGeneric` and the environment); its warning is returned. `get_person_filters` and `get_family_filters` take the name to show, which the caller computes with the name displayer and format of the report.

use std::path::Path;

use saga_calc::dbread::ReadDb;
use saga_calc::filters::{GenericFilter, Namespace, custom_filters, rules};
use saga_calc::remotemedia;
use saga_calc::symbols::Symbols;
use saga_db::DbError;
use saga_model::family::Family;
use saga_model::locationbase::LocationBase;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;

use crate::docgen::textdoc::TextDoc;
use crate::docgen::{INDEX_TYPE_ALP, IndexMark};
use crate::tr;

/// What a report needs to put a media's image in the document (`utils.insert_image`, `media_path_full` and `user.warn`): `media_path_full(database, path)`, the full name of a media file from its path as stored, and `user.warn(title, warning)`, where a missing file is reported.
pub struct MediaFiles<'a> {
    pub path_full: &'a dyn Fn(&dyn ReadDb, &str) -> String,
    pub warn: &'a dyn Fn(&str, &str),
}

/// The file a report reads for the media path `full`: the downloaded copy of a URL when there is one (a Saga addition, `port/notes.md`, M8), else `full`.
pub fn local_copy(full: String) -> String {
    if !remotemedia::is_remote(&full) {
        return full;
    }
    let thumb_dir = Path::new(&saga_calc::config::user_dirs().thumb_dir);
    remotemedia::cached(thumb_dir, &full).map_or(full, |p| p.to_string_lossy().into_owned())
}

/// `media_path_full(database, filename)` of gramps/gen/utils/file.py with the environment `env`: a URL or an absolute path unchanged, else the file under the tree's media path (`os.path.join`). Saga's `ReadDb` does not give the database's directory, so a relative media path is taken from the user's home, as Gramps does for a database without one.
pub fn media_path_full_in(db: &dyn ReadDb, filename: &str, env: &saga_db::file::FileEnv) -> String {
    saga_db::file::expand_media_path_full(db.get_mediapath().as_deref(), filename, None, env)
        .unwrap_or_else(|_| filename.to_owned())
}

/// [`media_path_full_in`] in the process's environment, a URL giving its [`local_copy`].
pub fn process_media_path_full(db: &dyn ReadDb, filename: &str) -> String {
    local_copy(media_path_full_in(
        db,
        filename,
        &saga_db::file::FileEnv::from_process(),
    ))
}

/// The command line's `User.warn`: the title and the warning, each on its line.
pub fn stderr_warn(title: &str, warning: &str) {
    eprintln!("{title}\n{warning}");
}

impl MediaFiles<'static> {
    /// The media files of the process: [`process_media_path_full`], the warnings on the standard error ([`stderr_warn`]).
    pub fn process() -> Self {
        MediaFiles {
            path_full: &process_media_path_full,
            warn: &stderr_warn,
        }
    }
}

/// `pt2cm`.
pub fn pt2cm(pt: f64) -> f64 {
    pt / 28.3465
}

/// `cm2pt`.
pub fn cm2pt(cm: f64) -> f64 {
    cm * 28.3465
}

/// `rgb_color`: a colour's components between 0 and 1.
pub fn rgb_color(color: (u8, u8, u8)) -> (f64, f64, f64) {
    (
        f64::from(color.0) / 255.0,
        f64::from(color.1) / 255.0,
        f64::from(color.2) / 255.0,
    )
}

/// `roman(num)`: "?" outside 1 to 3999.
pub fn roman(num: i64) -> String {
    if !(1..4000).contains(&num) {
        return "?".to_owned();
    }
    const VALS: [i64; 13] = [1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1];
    const NUMS: [&str; 13] = [
        "M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I",
    ];
    let mut num = num;
    let mut retval = String::new();
    for (value, letters) in VALS.iter().zip(NUMS) {
        let amount = num / value;
        retval += &letters.repeat(amount as usize);
        num -= value * amount;
    }
    retval
}

/// `place_name(dbase, place_handle)`: the place shown by the place displayer, empty without a handle.
pub fn place_name(dbase: &dyn ReadDb, place_handle: &str) -> Result<String, String> {
    if place_handle.is_empty() {
        return Ok(String::new());
    }
    let place = dbase
        .get_place_from_handle(place_handle)
        .map_err(|e| e.to_string())?;
    saga_calc::display_place::displayer()
        .display(dbase, Some(&place), None, -1)
        .map_err(|e| e.to_string())
}

/// `insert_image(database, doc, photo, user, w_cm, h_cm, alt, style_name, align)`: a picture of an image media at `filename`, its full path; the warning when the file does not exist.
#[allow(clippy::too_many_arguments)]
pub fn insert_image(
    database: &dyn ReadDb,
    doc: &mut dyn TextDoc,
    photo: &MediaRef,
    filename: &str,
    w_cm: f64,
    h_cm: f64,
    alt: &str,
    style_name: Option<&str>,
    align: &str,
) -> Result<Option<(String, String)>, DbError> {
    let media = database.get_media_from_handle(photo.r#ref.as_deref().unwrap_or(""))?;
    let mime_type = media.get_mime_type();
    if !mime_type.starts_with("image") {
        return Ok(None);
    }
    if std::path::Path::new(filename).exists() {
        let crop = photo.get_rectangle().map(|r| {
            [
                i64::from(r[0]),
                i64::from(r[1]),
                i64::from(r[2]),
                i64::from(r[3]),
            ]
        });
        doc.add_media(filename, align, w_cm, h_cm, alt, style_name, crop);
        Ok(None)
    } else {
        let no_file = tr("File does not exist");
        Ok(Some((
            tr("Could not add photo to page"),
            tr("%(str1)s: %(str2)s")
                .replace("%(str1)s", filename)
                .replace("%(str2)s", &no_file),
        )))
    }
}

/// `find_spouse(person, family)`: the other parent of the family.
pub fn find_spouse(person: &Person, family: Option<&Family>) -> Option<String> {
    let family = family?;
    let handle = if person.handle.is_some() && person.handle == family.father_handle {
        family.mother_handle.clone()
    } else {
        family.father_handle.clone()
    };
    handle.filter(|h| !h.is_empty())
}

/// `find_marriage(database, family)`: the first marriage event in which the family has the family role.
pub fn find_marriage(
    database: &dyn ReadDb,
    family: &Family,
) -> Result<Option<saga_model::event::Event>, DbError> {
    for event_ref in &family.event_ref_list {
        let event = database.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))?;
        if event.get_type().is_marriage() && event_ref.role.is_family() {
            return Ok(Some(event));
        }
    }
    Ok(None)
}

/// `get_person_mark(dbase, person)`: the index entry of a person, "name (birth - death)".
pub fn get_person_mark(
    dbase: &dyn ReadDb,
    person: Option<&Person>,
) -> Result<Option<IndexMark>, DbError> {
    let Some(person) = person else {
        return Ok(None);
    };
    let name = person.get_primary_name().get_name();
    let mut birth = " ".to_owned();
    let mut death = " ".to_owned();
    if let Some(birth_ref) = person.get_birth_ref() {
        let event = dbase.get_event_from_handle(birth_ref.r#ref.as_deref().unwrap_or(""))?;
        birth = saga_model::datebase::get_date(&event);
    }
    if let Some(death_ref) = person.get_death_ref() {
        let event = dbase.get_event_from_handle(death_ref.r#ref.as_deref().unwrap_or(""))?;
        death = saga_model::datebase::get_date(&event);
    }
    let key = if birth == " " && death == " " {
        name
    } else {
        format!("{name} ({birth} - {death})")
    };
    let mut mark = IndexMark::new(&key, INDEX_TYPE_ALP, 1);
    mark.handle = person.handle.clone();
    Ok(Some(mark))
}

/// `get_address_str(addr)`: the non-empty parts of an address, joined by the translation of "%(str1)s, %(str2)s".
pub fn get_address_str(addr: &dyn LocationBase) -> String {
    let elems = [
        addr.get_street(),
        addr.get_locality(),
        addr.get_city(),
        addr.get_county(),
        addr.get_state(),
        addr.get_country(),
        addr.get_postal_code(),
        addr.get_phone(),
    ];
    let mut addr_str = String::new();
    for info in elems {
        if info.is_empty() {
            continue;
        }
        if addr_str.is_empty() {
            addr_str = info.to_owned();
        } else {
            addr_str = tr("%(str1)s, %(str2)s")
                .replace("%(str1)s", &addr_str)
                .replace("%(str2)s", info);
        }
    }
    addr_str
}

fn rule(module: &str, name: &str, arg: Vec<String>) -> std::sync::Arc<dyn rules::Rule> {
    rules::lookup(module, name)
        .unwrap_or_else(|| panic!("the rule {module}.{name} exists"))
        .new_rule(arg, false, false)
}

/// `get_person_filters(person, include_single, name_format)`: the person alone (named `name`), everyone, their descendants, descendant families, ancestors, people with a common ancestor, then the custom person filters. `person` is `(name, saga_id)`, `None` for no person.
pub fn get_person_filters(
    person: Option<(&str, &str)>,
    include_single: bool,
) -> Vec<GenericFilter> {
    let (name, saga_id) = match person {
        Some((name, saga_id)) => (name.to_owned(), saga_id.to_owned()),
        None => (tr("PERSON"), String::new()),
    };
    let mut the_filters = Vec::new();
    if include_single {
        let mut filt_id = GenericFilter::new(Namespace::Person);
        filt_id.set_name(&name);
        filt_id.add_rule(rule("person", "HasIdOf", vec![saga_id.clone()]));
        the_filters.push(filt_id);
    }
    let deferred = |message: &str, with_name: bool, rule_name: &str, arg: Vec<String>| {
        let mut filt = GenericFilter::deferred(
            Namespace::Person,
            message,
            if with_name { &name } else { "" },
        );
        filt.add_rule(rule("person", rule_name, arg));
        filt
    };
    the_filters.push(deferred("Entire Database", false, "Everyone", vec![]));
    the_filters.push(deferred(
        "Descendants of %s",
        true,
        "IsDescendantOf",
        vec![saga_id.clone(), "1".to_owned()],
    ));
    the_filters.push(deferred(
        "Descendant Families of %s",
        true,
        "IsDescendantFamilyOf",
        vec![saga_id.clone(), "1".to_owned()],
    ));
    the_filters.push(deferred(
        "Ancestors of %s",
        true,
        "IsAncestorOf",
        vec![saga_id.clone(), "1".to_owned()],
    ));
    the_filters.push(deferred(
        "People with common ancestor with %s",
        true,
        "HasCommonAncestorWith",
        vec![saga_id],
    ));
    if let Some(custom) = custom_filters() {
        the_filters.extend(custom.get_filters("Person").iter().map(|f| (**f).clone()));
    }
    the_filters
}

/// `get_family_filters(database, family, include_single, name_format)`: the family alone, every family, descendant families, ancestor families, then the custom family filters. `family` is `(father_name, mother_name, saga_id)` with Gramps' "unknown father" and "unknown mother" for a missing parent, `None` for no family.
pub fn get_family_filters(
    family: Option<(&str, &str, &str)>,
    include_single: bool,
) -> Vec<GenericFilter> {
    let (name, saga_id) = match family {
        Some((father_name, mother_name, saga_id)) => (
            tr("%(father_name)s and %(mother_name)s (%(family_id)s)")
                .replace("%(father_name)s", father_name)
                .replace("%(mother_name)s", mother_name)
                .replace("%(family_id)s", saga_id),
            saga_id.to_owned(),
        ),
        None => (tr("FAMILY"), String::new()),
    };
    let mut the_filters = Vec::new();
    if include_single {
        let mut filt_id = GenericFilter::new(Namespace::Family);
        filt_id.set_name(&name);
        filt_id.add_rule(rule("family", "HasIdOf", vec![saga_id.clone()]));
        the_filters.push(filt_id);
    }
    let deferred = |message: &str, with_name: bool, rule_name: &str, arg: Vec<String>| {
        let mut filt = GenericFilter::deferred(
            Namespace::Family,
            message,
            if with_name { &name } else { "" },
        );
        filt.add_rule(rule("family", rule_name, arg));
        filt
    };
    the_filters.push(deferred("Every family", false, "AllFamilies", vec![]));
    the_filters.push(deferred(
        "Descendant Families of %s",
        true,
        "IsDescendantOf",
        vec![saga_id.clone(), "1".to_owned()],
    ));
    the_filters.push(deferred(
        "Ancestor Families of %s",
        true,
        "IsAncestorOf",
        vec![saga_id, "1".to_owned()],
    ));
    if let Some(custom) = custom_filters() {
        the_filters.extend(custom.get_filters("Family").iter().map(|f| (**f).clone()));
    }
    the_filters
}

/// `get_gender_symbol(person)`.
pub fn get_gender_symbol(person: &Person) -> String {
    Symbols::new()
        .get_symbol_for_string(person.gender as usize)
        .to_owned()
}
