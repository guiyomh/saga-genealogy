//! "Compare with another tree": reading the tree someone sent, and adding what the user chose from it, a Saga addition (`port/notes.md`, M9).
//!
//! [`read`] reads the file into a tree in memory, apart from the user's; `saga_calc::tool::comparetrees` says what it has more; [`add`] writes the lines and the people chosen, in one transaction. What is added cites the other tree as its source, with a low confidence: it is to check against the records.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use saga_calc::records::{act_of, is_record};
use saga_calc::tool::comparetrees::{
    self, Answers, Change, Comparison, Offer, Part, PlaceMatch, RowId, Side, Surnames, Theirs,
};
use saga_calc::tool::normalizeplaces::{self, Level, NodeKind, key};
use saga_db::generic::DbGeneric;
use saga_db::txn::DbTxn;
use saga_db::user::User;
use saga_db::{DbError, DbObject};
use saga_gedcom::exportgedcom::gedcom_date;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;

pub(crate) mod geneanet_tree;

use crate::edit::SaveError;
use crate::exchange::{Format, ImportFailure, import_file};
use crate::i18n::tr;
use crate::media::{MediaPaths, media_for_file};
use crate::media_files::with_files;
use crate::records::mark_record;
use geneanet_tree::Unpacked;

/// The tree someone sent, in memory.
pub struct OtherTree {
    pub db: DbGeneric,
    pub file: PathBuf,
    gedcom: bool,
    files: HashMap<Handle, (PathBuf, String)>,
    /// The images of a recording, which has them inside.
    _images: Option<Unpacked>,
    /// The people of a recording, in its order.
    seen: Vec<Option<Handle>>,
}

/// The files of a folder and of those in it, by their name in lower case.
fn files_of(folder: &Path, depth: usize, found: &mut HashMap<String, PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        // A link may lead out of the folder.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() && depth > 0 {
            files_of(&path, depth - 1, found);
        } else if kind.is_file() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            found.entry(name).or_insert(path);
        }
    }
}

/// Read the tree of `file`, a GEDCOM file another format Saga imports, a tree of Saga, or a recording of Saga's browser extension. Its images are looked for by name beside it and in `folder`: never at the address the file gives, which is another computer's.
pub fn read(
    file: &Path,
    folder: Option<&Path>,
    user: Box<dyn User>,
) -> Result<OtherTree, ImportFailure> {
    if file.extension().is_some_and(|e| e == "tar") {
        return geneanet_tree::read(file, user);
    }
    let format = Format::of(file);
    let is_saga = file.extension().is_some_and(|e| e == "saga");
    let db = if is_saga {
        crate::tree::snapshot(file).map_err(|error| {
            ImportFailure::Failed(vec![crate::exchange::Message::error(
                error.title(),
                error.message(),
            )])
        })?
    } else {
        let mut db = DbGeneric::new();
        import_file(&mut db, file, None, user)?;
        db
    };
    let mut near = HashMap::new();
    if let Some(parent) = file.parent() {
        files_of(parent, 0, &mut near);
    }
    if let Some(folder) = folder {
        files_of(folder, 6, &mut near);
    }
    let mut files = HashMap::new();
    for media in media_of(&db) {
        let name = media.path.rsplit(['/', '\\']).next().unwrap_or_default();
        if let (Some(handle), Some(path)) = (media.handle, near.get(&name.to_lowercase())) {
            let checksum = saga_db::file::create_checksum(&path.to_string_lossy());
            files.insert(handle, (path.clone(), checksum));
        }
    }
    Ok(OtherTree {
        db,
        file: file.to_owned(),
        gedcom: format == Some(Format::Gedcom),
        files,
        _images: None,
        seen: Vec::new(),
    })
}

fn media_of(db: &DbGeneric) -> impl Iterator<Item = Media> + '_ {
    db.iter_objects::<Media>().filter_map(Result::ok)
}

impl OtherTree {
    pub fn people(&self) -> usize {
        self.db.get_number_of(saga_db::dbconst::ObjKey::Person)
    }

    /// The name of whoever made the tree, as the file gives it.
    pub fn author(&self) -> String {
        self.db.get_researcher().name.trim().to_owned()
    }

    /// The path of the file of one of its images, when the user received it.
    pub fn image(&self, media: &Handle) -> Option<&Path> {
        self.files.get(media).map(|(path, _)| path.as_path())
    }

    /// The people of a recording in this tree, in the order of `Recording::people`; `None` for one it does not tell from the others.
    pub(crate) fn seen(&self) -> &[Option<Handle>] {
        &self.seen
    }

    /// The checksum of the file of one of its images, when the user received it.
    pub(crate) fn checksum(&self, media: &Handle) -> Option<&str> {
        self.files.get(media).map(|(_, checksum)| checksum.as_str())
    }

    /// Compare it with the user's tree.
    pub fn compare(&self, mine: &DbGeneric, answers: &Answers) -> Comparison {
        let theirs = Theirs {
            db: &self.db,
            files: &self.files,
            written: &|date| {
                let text = self.gedcom.then(|| gedcom_date(date));
                text.flatten()
            },
        };
        comparetrees::compare(mine, &theirs, answers)
    }
}

/// A text with a name after "of": in French "de Paul" but "d’Anne".
pub fn of_name(text: &str, name: &str) -> String {
    let first = name.chars().next().map(|c| key(&c.to_string()));
    let vowel = first.is_some_and(|c| "aeiouyh".contains(&c) && !c.is_empty());
    if vowel && text.contains("de %s") {
        return text.replace("de %s", &format!("d’{name}"));
    }
    text.replace("%s", name)
}

/// The title of the source that what comes from the tree of `owner` cites.
pub fn source_title(owner: &str) -> String {
    of_name(&tr("Family tree of %s"), owner)
}

/// What the user chose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Choice {
    /// The people of theirs to add.
    pub people: HashSet<Handle>,
    pub rows: HashSet<RowId>,
}

/// What [`add`] added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Added {
    pub people: usize,
    /// The lines: dates, places, notes…, not the images.
    pub facts: usize,
    pub images: usize,
}

struct Adding<'a> {
    theirs: &'a OtherTree,
    comparison: &'a Comparison,
    choice: &'a Choice,
    owner: &'a str,
    source: Option<Handle>,
    /// The citations of the other tree, by the person of theirs, their page and whether it is private: people of one name have each their own.
    citations: HashMap<(Handle, String, bool), Handle>,
    /// The sources of the user's tree, by title and author.
    sources: Option<HashMap<(String, String), Handle>>,
    copied_citations: HashMap<(Handle, bool), Handle>,
    places: HashMap<Handle, Handle>,
    /// The places created, by the place around them, their name and whether they are private.
    new_places: HashMap<(Option<Handle>, String, bool), Handle>,
    media: HashMap<Handle, Media>,
    /// The media of theirs in the user's tree.
    done_media: HashMap<Handle, Handle>,
    /// The media this transaction added, by the checksum of their file.
    by_file: HashMap<String, Handle>,
    /// The people of theirs, and who they are in the user's tree.
    people: HashMap<Handle, Handle>,
    added: Added,
}

type Done<T = ()> = Result<T, SaveError>;

/// "Louis Moreau (1765–1834)": the years tell the people of one name apart.
fn name_and_years(side: &Side) -> String {
    let year = |year: i64| match year {
        0 => "?".to_owned(),
        year => year.to_string(),
    };
    match side.years {
        (0, 0) => side.name.clone(),
        (birth, death) => format!("{} ({}–{})", side.name, year(birth), year(death)),
    }
}

fn cite(list: &mut Vec<Handle>, citation: Handle) {
    if !list.contains(&citation) {
        list.push(citation);
    }
}

fn refer(list: &mut Vec<MediaRef>, media: Handle, private: bool) {
    if !list.iter().any(|r| r.r#ref.as_ref() == Some(&media)) {
        let mut reference = MediaRef::new();
        reference.r#ref = Some(media);
        reference.private = private;
        list.push(reference);
    }
}

/// Whether the reference of theirs to one of their images is private.
fn image_is_private(list: &[MediaRef], media: &Handle) -> bool {
    list.iter()
        .any(|r| r.private && r.r#ref.as_ref() == Some(media))
}

/// A name of theirs as the user writes names, without what it cites, which stays in their tree.
fn own_name(name: &Name, surnames: Surnames) -> Name {
    let mut name = surnames.apply(name);
    name.citation_list.clear();
    name.note_list.clear();
    name
}

/// The names in the text of a place, "Le Port, Atlantis".
fn parts(text: &str) -> Vec<String> {
    let names = text.split(',').map(key);
    names.filter(|name| !name.is_empty()).collect()
}

impl Adding<'_> {
    fn wants(&self, owner: &Handle, part: &Part) -> bool {
        self.choice.rows.contains(&(owner.clone(), part.clone()))
    }

    /// An object of their tree; `None` for a link to nothing, which a damaged tree may have.
    fn of_theirs<T: DbObject>(&self, handle: &str) -> Done<Option<T>> {
        match self.theirs.db.get_from_handle(handle) {
            Ok(object) => Ok(Some(object)),
            Err(DbError::Handle(_)) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    /// Whether they marked as private a person whom the user has as public: what is taken of the person must say so itself.
    fn hides_more(&self, db: &DbGeneric, theirs: &Handle) -> Done<bool> {
        let other: Person = self.theirs.db.get_from_handle(theirs)?;
        if !other.private {
            return Ok(false);
        }
        match self.people.get(theirs) {
            Some(mine) => Ok(!db.get_from_handle::<Person>(mine)?.private),
            None => Ok(true),
        }
    }

    /// Whether an event of theirs is private, itself or by what it is of: the person, the family, one of the couple.
    fn event_is_private(&self, db: &DbGeneric, side: &Side, event: &Event) -> Done<bool> {
        let handle = event.handle.clone().unwrap_or_default();
        let reference_is_private = |list: &[EventRef]| {
            list.iter()
                .any(|r| r.private && r.r#ref.as_ref() == Some(&handle))
        };
        let person: Person = self.theirs.db.get_from_handle(&side.theirs)?;
        if event.private
            || reference_is_private(&person.event_ref_list)
            || self.hides_more(db, &side.theirs)?
        {
            return Ok(true);
        }
        let of = self
            .theirs
            .db
            .find_backlink_handles(&handle, Some(&["Family"]));
        for (_, family) in of {
            let Some(family) = self.of_theirs::<Family>(&family)? else {
                continue;
            };
            if family.private || reference_is_private(&family.event_ref_list) {
                return Ok(true);
            }
            for parent in [&family.father_handle, &family.mother_handle] {
                let parent = parent.as_ref().filter(|h| !h.is_empty());
                if let Some(parent) = parent
                    && self.of_theirs::<Person>(parent)?.is_some_and(|p| p.private)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Whether the name and the years of a person of theirs, which the citations say, tell something private.
    fn years_are_private(&self, side: &Side) -> Done<bool> {
        let person: Person = self.theirs.db.get_from_handle(&side.theirs)?;
        let mut private = person.private || person.primary_name.private;
        for index in [person.birth_ref_index, person.death_ref_index] {
            let reference = usize::try_from(index).ok();
            let Some(reference) = reference.and_then(|i| person.event_ref_list.get(i)) else {
                continue;
            };
            let event = reference.r#ref.as_deref().unwrap_or_default();
            private |=
                reference.private || self.of_theirs::<Event>(event)?.is_some_and(|e| e.private);
        }
        Ok(private)
    }

    /// The citation of the other tree that says `page` of a person, created the first time.
    fn citation(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        side: &Side,
        page: &str,
        private: bool,
    ) -> Done<Handle> {
        let private = private || self.years_are_private(side)?;
        let key = (side.theirs.clone(), page.to_owned(), private);
        if let Some(handle) = self.citations.get(&key) {
            return Ok(handle.clone());
        }
        let source = match &self.source {
            Some(handle) => handle.clone(),
            None => {
                let title = source_title(self.owner);
                let known = db
                    .iter_objects::<Source>()
                    .filter_map(Result::ok)
                    .find(|s| s.title == title);
                match known.and_then(|s| s.handle) {
                    Some(handle) => handle,
                    None => {
                        let mut source = Source::new();
                        source.title = title;
                        source.author = self.owner.to_owned();
                        db.add(&mut source, trans, true)?
                    }
                }
            }
        };
        self.source = Some(source.clone());
        let mut citation = Citation::new();
        citation.source_handle = Some(source);
        citation.page = page.to_owned();
        citation.confidence = Citation::CONF_LOW;
        citation.private = private;
        let handle = db.add(&mut citation, trans, true)?;
        self.citations.insert(key, handle.clone());
        Ok(handle)
    }

    /// A citation of theirs copied into the user's tree, with its source unless the user has it.
    fn copy_citation(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        handle: &Handle,
        private: bool,
    ) -> Done<Option<Handle>> {
        let Ok(theirs) = self.theirs.db.get_from_handle::<Citation>(handle) else {
            return Ok(None);
        };
        // A private record and a public one that share a citation have each their own.
        let known = (handle.clone(), private || theirs.private);
        if let Some(done) = self.copied_citations.get(&known) {
            return Ok(Some(done.clone()));
        }
        let of = theirs.source_handle.as_deref().unwrap_or_default();
        let Ok(source) = self.theirs.db.get_from_handle::<Source>(of) else {
            return Ok(None);
        };
        let sources = self.sources.get_or_insert_with(|| {
            db.iter_objects::<Source>()
                .filter_map(Result::ok)
                .filter_map(|s| Some(((key(&s.title), key(&s.author)), s.handle?)))
                .collect()
        });
        let name = (key(&source.title), key(&source.author));
        let source_handle = match sources.get(&name) {
            Some(handle) => handle.clone(),
            None => {
                let mut new = Source::new();
                new.title = source.title.clone();
                new.author = source.author.clone();
                new.pubinfo = source.pubinfo.clone();
                new.abbrev = source.abbrev.clone();
                new.private = source.private;
                let handle = db.add(&mut new, trans, true)?;
                sources.insert(name, handle.clone());
                handle
            }
        };
        let mut citation = Citation::new();
        citation.source_handle = Some(source_handle);
        citation.page = theirs.page.clone();
        citation.date = theirs.date.clone();
        citation.confidence = theirs.confidence;
        citation.private = private || theirs.private;
        citation.attribute_list = theirs.attribute_list.clone();
        for note in &theirs.note_list {
            let note = self.copy_note(db, trans, note, false)?;
            citation.note_list.extend(note);
        }
        let done = db.add(&mut citation, trans, true)?;
        self.copied_citations.insert(known, done.clone());
        Ok(Some(done))
    }

    /// Say of a copied citation, on the event that gets it, that it is not its record or that it is, as their event says.
    fn copy_record_mark(
        &self,
        db: &DbGeneric,
        event: &Event,
        citation: &Handle,
        target: &mut Event,
        copy: &Handle,
    ) -> Done {
        let Some(act) = act_of(&event.r#type) else {
            return Ok(());
        };
        let theirs: Citation = self.theirs.db.get_from_handle(citation)?;
        let is = is_record(&self.theirs.db, event, &theirs, act);
        mark_record(db, target, &db.get_from_handle(copy)?, is);
        Ok(())
    }

    fn copy_note(
        &self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        handle: &Handle,
        private: bool,
    ) -> Done<Option<Handle>> {
        let Ok(theirs) = self.theirs.db.get_from_handle::<Note>(handle) else {
            return Ok(None);
        };
        // The text alone: its links are to objects of their tree.
        let mut note = Note::new(&theirs.get());
        note.format = theirs.format;
        note.r#type = theirs.r#type.clone();
        note.private = private || theirs.private;
        Ok(Some(db.add(&mut note, trans, true)?))
    }

    /// The names of the private places around a place of theirs.
    fn private_around(&self, place: Option<&Place>) -> HashSet<String> {
        let mut names = HashSet::new();
        let mut seen = HashSet::new();
        let outer = |place: &Place| -> Vec<Handle> {
            let refs = place.placeref_list.iter();
            refs.filter_map(|r| r.r#ref.clone()).collect()
        };
        let mut next = place.map(outer).unwrap_or_default();
        while let Some(handle) = next.pop() {
            if !seen.insert(handle.clone()) {
                continue;
            }
            if let Ok(place) = self.theirs.db.get_from_handle::<Place>(&handle) {
                if place.private {
                    let all = std::iter::once(&place.name).chain(&place.alt_names);
                    names.extend(all.flat_map(|name| parts(&name.value)));
                }
                next.extend(outer(&place));
            }
        }
        names
    }

    fn place(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        theirs: &Handle,
    ) -> Done<Option<Handle>> {
        if let Some(done) = self.places.get(theirs) {
            return Ok(Some(done.clone()));
        }
        let handle = match self.comparison.places.get(theirs) {
            None => return Ok(None),
            Some(PlaceMatch::Known(handle)) => handle.clone(),
            Some(PlaceMatch::New {
                parent,
                names,
                commune,
            }) => {
                let mut around = parent.clone();
                let itself = self.theirs.db.get_from_handle::<Place>(theirs).ok();
                let hidden = self.private_around(itself.as_ref());
                for (rank, name) in names.iter().enumerate() {
                    // A place kept as one text, "Le Port, Atlantis", also names the places around it.
                    let last = rank + 1 == names.len();
                    let private = itself.as_ref().is_some_and(|itself| {
                        let mut named = parts(name);
                        if last {
                            for own in parts(&itself.name.value) {
                                if let Some(at) = named.iter().position(|part| *part == own) {
                                    named.remove(at);
                                }
                            }
                        }
                        (itself.private && last) || named.iter().any(|part| hidden.contains(part))
                    });
                    let at = (around.clone(), key(name), private);
                    if let Some(known) = self.new_places.get(&at) {
                        around = Some(known.clone());
                        continue;
                    }
                    let kind = if *commune == Some(rank) {
                        NodeKind::Item(Level::Commune)
                    } else if parent.is_some() {
                        NodeKind::Locality
                    } else {
                        NodeKind::Unknown
                    };
                    let mut place = Place::new();
                    place.name = PlaceName {
                        value: name.clone(),
                        ..PlaceName::new()
                    };
                    place.place_type = normalizeplaces::place_type(kind, &Default::default());
                    if last && let Some(itself) = &itself {
                        place.lat = itself.lat.clone();
                        place.long = itself.long.clone();
                    }
                    place.private = private;
                    place.placeref_list = around
                        .iter()
                        .map(|outer| PlaceRef {
                            r#ref: Some(outer.clone()),
                            ..PlaceRef::default()
                        })
                        .collect();
                    let handle = db.add(&mut place, trans, true)?;
                    self.new_places.insert(at, handle.clone());
                    around = Some(handle);
                }
                match around {
                    Some(handle) => handle,
                    None => return Ok(None),
                }
            }
        };
        self.places.insert(theirs.clone(), handle.clone());
        Ok(Some(handle))
    }

    /// Read the files of the images chosen, before the transaction that copies them.
    fn read_images(&mut self, db: &DbGeneric, chosen: &[&RowId]) -> Done {
        let paths = MediaPaths::of(db);
        let (mut by_checksum, mut by_path) = (HashMap::new(), HashMap::new());
        for media in media_of(db) {
            let Some(handle) = media.handle else { continue };
            by_path.entry(media.path).or_insert(handle.clone());
            if !media.checksum.is_empty() {
                by_checksum.entry(media.checksum).or_insert(handle);
            }
        }
        for (_, part) in chosen {
            let Part::Media(handle) = part else { continue };
            let Ok(theirs) = self.theirs.db.get_from_handle::<Media>(handle) else {
                continue;
            };
            let mut media = match self.theirs.files.get(handle) {
                Some((_, checksum)) if by_checksum.contains_key(checksum) => {
                    let known = by_checksum[checksum].clone();
                    self.done_media.insert(handle.clone(), known);
                    continue;
                }
                Some((file, _)) => {
                    let Some(media) = media_for_file(&paths, file) else {
                        continue;
                    };
                    media
                }
                None => {
                    if let Some(known) = by_path.get(&theirs.path) {
                        self.done_media.insert(handle.clone(), known.clone());
                        continue;
                    }
                    let mut media = Media::new();
                    media.path = theirs.path.clone();
                    media.mime = theirs.mime.clone();
                    media
                }
            };
            if !theirs.desc.trim().is_empty() {
                media.desc = theirs.desc.trim().to_owned();
            }
            media.date = theirs.date.clone();
            media.private = theirs.private;
            self.media.insert(handle.clone(), media);
        }
        Ok(())
    }

    fn media(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        theirs: &Handle,
    ) -> Done<Option<Handle>> {
        if let Some(done) = self.done_media.get(theirs) {
            return Ok(Some(done.clone()));
        }
        let Some(mut media) = self.media.remove(theirs) else {
            return Ok(None);
        };
        // Two media of theirs may be one file.
        let same = match self.by_file.get(&media.checksum) {
            Some(handle) => Some(handle.clone()),
            None => media_of(db)
                .find(|m| m.path == media.path && m.checksum == media.checksum)
                .and_then(|m| m.handle),
        };
        let handle = match same {
            Some(handle) => handle,
            None => db.add(&mut media, trans, true)?,
        };
        self.done_media.insert(theirs.clone(), handle.clone());
        Ok(Some(handle))
    }

    fn add_people(&mut self, db: &mut DbGeneric, trans: &mut DbTxn) -> Done {
        for side in &self.comparison.absent {
            if !self.choice.people.contains(&side.theirs) {
                continue;
            }
            let theirs: Person = self.theirs.db.get_from_handle(&side.theirs)?;
            let mut person = Person::new();
            person.primary_name = own_name(&theirs.primary_name, self.comparison.surnames);
            person.alternate_names = theirs
                .alternate_names
                .iter()
                .map(|n| own_name(n, self.comparison.surnames))
                .collect();
            person.gender = theirs.gender;
            person.private = theirs.private;
            let citation = self.citation(db, trans, side, &name_and_years(side), false)?;
            person.citation_list.push(citation);
            let handle = db.add(&mut person, trans, true)?;
            self.people.insert(side.theirs.clone(), handle);
            self.added.people += 1;
        }
        Ok(())
    }

    /// The family of the user's for one of theirs, created when there is none; `None` when nobody of it is in the tree.
    fn family(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        theirs: &Family,
    ) -> Done<Option<Handle>> {
        let people = &self.people;
        let known = |h: &Handle| people.get(h).cloned();
        if let Some(handle) = comparetrees::family_of(db, theirs, &known) {
            return Ok(Some(handle));
        }
        let father = theirs.father_handle.as_ref().and_then(known);
        let mother = theirs.mother_handle.as_ref().and_then(known);
        let mut family = Family::new();
        family.r#type = theirs.r#type.clone();
        family.private = theirs.private;
        for parent in [&theirs.father_handle, &theirs.mother_handle] {
            if let Some(parent) = parent.as_ref().filter(|h| self.people.contains_key(*h)) {
                family.private |= self.hides_more(db, parent)?;
            }
        }
        family.father_handle = father.clone();
        family.mother_handle = mother.clone();
        let handle = db.add(&mut family, trans, true)?;
        for parent in [father, mother].into_iter().flatten() {
            let mut person: Person = db.get_from_handle(&parent)?;
            person.add_family_handle(handle.clone());
            db.commit(&mut person, trans, None);
        }
        Ok(Some(handle))
    }

    /// Link the people added, and those the user asked to link, to their relatives.
    fn link(&mut self, db: &mut DbGeneric, trans: &mut DbTxn) -> Done {
        let mut families: Vec<Handle> = Vec::new();
        let mut active: HashMap<Handle, HashSet<Handle>> = HashMap::new();
        for side in &self.comparison.absent {
            if !self.choice.people.contains(&side.theirs) {
                continue;
            }
            let person: Person = self.theirs.db.get_from_handle(&side.theirs)?;
            let around = person.parent_family_list.iter().chain(&person.family_list);
            for family in around {
                families.push(family.clone());
                let active = active.entry(family.clone()).or_default();
                active.insert(side.theirs.clone());
            }
        }
        for (relative, part) in &self.choice.rows {
            if let Part::Tie(family) = part {
                families.push(family.clone());
                let active = active.entry(family.clone()).or_default();
                active.insert(relative.clone());
                self.added.facts += 1;
            }
        }
        let mut seen = HashSet::new();
        for of_theirs in families {
            if !seen.insert(of_theirs.clone()) {
                continue;
            }
            let active = &active[&of_theirs];
            let theirs: Family = self.theirs.db.get_from_handle(&of_theirs)?;
            let parents: Vec<Handle> = [&theirs.father_handle, &theirs.mother_handle]
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            let children = theirs.child_ref_list.iter();
            let children: Vec<(Handle, ChildRef)> = children
                .filter_map(|r| Some((r.r#ref.clone()?, r.clone())))
                .collect();
            let all = parents.iter().chain(children.iter().map(|(h, _)| h));
            if all.filter(|h| self.people.contains_key(*h)).count() < 2 {
                continue;
            }
            let Some(handle) = self.family(db, trans, &theirs)? else {
                continue;
            };
            let mut family: Family = db.get_from_handle(&handle)?;
            for (parent, is_father) in [
                (&theirs.father_handle, true),
                (&theirs.mother_handle, false),
            ] {
                let Some(parent) = parent.as_ref().filter(|h| active.contains(*h)) else {
                    continue;
                };
                let slot = if is_father {
                    &mut family.father_handle
                } else {
                    &mut family.mother_handle
                };
                if slot.as_ref().is_some_and(|h| !h.is_empty()) {
                    continue;
                }
                let Some(mine) = self.people.get(parent) else {
                    continue;
                };
                *slot = Some(mine.clone());
                let mut person: Person = db.get_from_handle(mine)?;
                person.add_family_handle(handle.clone());
                db.commit(&mut person, trans, None);
            }
            let parent_added = parents.iter().any(|h| active.contains(h));
            let sibling_added = children.iter().any(|(h, _)| active.contains(h));
            for (child, reference) in children {
                let Some(mine) = self.people.get(&child) else {
                    continue;
                };
                if family
                    .child_ref_list
                    .iter()
                    .any(|r| r.r#ref.as_ref() == Some(mine))
                {
                    continue;
                }
                let mut person: Person = db.get_from_handle(mine)?;
                let orphan = person.parent_family_list.is_empty();
                // A child the user has elsewhere stays there; one without parents comes with their brother or their mother.
                let wanted = active.contains(&child) || parent_added || sibling_added;
                if !orphan || !wanted {
                    continue;
                }
                let mut child_ref = ChildRef::new();
                child_ref.r#ref = Some(mine.clone());
                child_ref.frel = reference.frel;
                child_ref.mrel = reference.mrel;
                child_ref.private =
                    reference.private || theirs.private || self.hides_more(db, &child)?;
                family.add_child_ref(child_ref);
                person.add_parent_family_handle(handle.clone());
                db.commit(&mut person, trans, None);
            }
            let refs = std::mem::take(&mut family.child_ref_list);
            family.child_ref_list = crate::edit::children_by_birth(db, &refs);
            db.commit(&mut family, trans, None);
        }
        Ok(())
    }

    /// Add the lines chosen of an event of theirs.
    fn event(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        side: &Side,
        theirs: &Handle,
    ) -> Done {
        let Some(plan) = self.comparison.events.get(theirs) else {
            return Ok(());
        };
        let event: Event = self.theirs.db.get_from_handle(theirs)?;
        let person = self.people.get(&side.theirs).cloned().unwrap_or_default();
        let mine = plan.mine.clone();
        let take = |adding: &Self, part: Part, change: Option<Change>| {
            adding.wants(theirs, &part).then_some(change).flatten()
        };
        let date = take(self, Part::Date, plan.date);
        let place = take(self, Part::Place, plan.place);
        let what = self.wants(theirs, &Part::What).then_some(match &mine {
            Some(handle) => {
                let mine: Event = db.get_from_handle(handle)?;
                if mine.description.is_empty() {
                    Change::Fill
                } else {
                    Change::Differ
                }
            }
            None => Change::Fill,
        });
        let rows = side.rows.iter();
        let page = rows
            .filter(|r| matches!(&r.offer, Offer::Take((h, _)) if h == theirs))
            .map(|r| r.source.clone())
            .find(|text| !text.is_empty())
            .unwrap_or_else(|| name_and_years(side));
        let private = self.event_is_private(db, side, &event)?;
        let mut source_is_private = private;
        for citation in &event.citation_list {
            let citation = self.of_theirs::<Citation>(citation)?;
            source_is_private |= citation.is_some_and(|c| c.private);
        }
        let citation = self.citation(db, trans, side, &page, source_is_private)?;
        self.added.facts += [date, place, what].iter().flatten().count();
        // What says something else goes into an event apart: what the user wrote stays.
        let differ = |change: Option<Change>| change == Some(Change::Differ);
        let apart = mine.is_some() && (differ(date) || differ(place) || differ(what));
        let mut targets: Vec<(Option<Handle>, bool)> = Vec::new();
        if mine.is_some() {
            targets.push((mine.clone(), false));
        }
        if apart || (mine.is_none() && (date.is_some() || place.is_some() || what.is_some())) {
            targets.push((None, true));
        }
        let mut first: Option<Handle> = None;
        for (handle, second) in targets {
            let mut target: Event = match &handle {
                Some(handle) => db.get_from_handle(handle)?,
                None => Event::new(),
            };
            let before = target.clone();
            let here = |change: Option<Change>| {
                change.is_some_and(|c| mine.is_none() || (c == Change::Differ) == second)
            };
            if here(date) {
                target.date = event.date.clone();
            }
            if here(place)
                && let Some(place) = self.place(db, trans, &event.place)?
            {
                target.place = place;
            }
            if here(what) {
                target.description = event.description.trim().to_owned();
            }
            if handle.is_none() {
                target.r#type = event.r#type.clone();
                target.private = private;
            }
            // Something private in an event of the user's: the event says more than they wanted to show.
            target.private |= private && [date, place, what].into_iter().any(here);
            // The first event takes the rest: the source, the notes, the images.
            if first.is_none() {
                if self.wants(theirs, &Part::Source) {
                    for citation in &event.citation_list {
                        if let Some(copy) = self.copy_citation(db, trans, citation, private)? {
                            cite(&mut target.citation_list, copy.clone());
                            self.copy_record_mark(db, &event, citation, &mut target, &copy)?;
                        }
                    }
                    self.added.facts += 1;
                }
                for note in &event.note_list {
                    if self.wants(theirs, &Part::Note(note.clone())) {
                        let note = self.copy_note(db, trans, note, private)?;
                        target.note_list.extend(note);
                        self.added.facts += 1;
                    }
                }
                for media in self.images_of(theirs) {
                    let private = private || image_is_private(&event.media_list, &media);
                    if let Some(media) = self.media(db, trans, &media)? {
                        refer(&mut target.media_list, media, private);
                        self.added.images += 1;
                    }
                }
            }
            if target != before {
                cite(&mut target.citation_list, citation.clone());
            }
            match handle {
                Some(handle) => {
                    if target != before {
                        db.commit(&mut target, trans, None);
                    }
                    first.get_or_insert(handle);
                }
                None => {
                    let new = db.add(&mut target, trans, true)?;
                    self.attach(db, trans, theirs, &person, &new)?;
                    first.get_or_insert(new);
                }
            }
        }
        if first.is_none() {
            // Without the event, its notes and its images are the person's.
            let mut owner: Person = db.get_from_handle(&person)?;
            for note in &event.note_list {
                if self.wants(theirs, &Part::Note(note.clone())) {
                    let note = self.copy_note(db, trans, note, private)?;
                    owner.note_list.extend(note);
                    self.added.facts += 1;
                }
            }
            for media in self.images_of(theirs) {
                let private = private || image_is_private(&event.media_list, &media);
                if let Some(media) = self.media(db, trans, &media)? {
                    refer(&mut owner.media_list, media, private);
                    self.added.images += 1;
                }
            }
            db.commit(&mut owner, trans, None);
        }
        Ok(())
    }

    /// The images chosen of an object of theirs.
    fn images_of(&self, owner: &Handle) -> Vec<Handle> {
        let mut images: Vec<Handle> = self
            .choice
            .rows
            .iter()
            .filter(|(of, _)| of == owner)
            .filter_map(|(_, part)| match part {
                Part::Media(media) => Some(media.clone()),
                _ => None,
            })
            .collect();
        images.sort();
        images
    }

    /// Give a new event to the person, or to the family when it is a marriage's.
    fn attach(
        &mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        theirs: &Handle,
        person: &Handle,
        event: &Handle,
    ) -> Done {
        let mut reference = EventRef::new();
        reference.r#ref = Some(event.clone());
        let of = self
            .theirs
            .db
            .find_backlink_handles(theirs, Some(&["Family"]));
        if let Some((_, family)) = of.first() {
            let family: Family = self.theirs.db.get_from_handle(family)?;
            if let Some(handle) = self.family(db, trans, &family)? {
                let mut family: Family = db.get_from_handle(&handle)?;
                reference.role = saga_model::eventroletype::EventRoleType::from_value(
                    saga_model::eventroletype::EventRoleType::FAMILY,
                );
                family.add_event_ref(reference);
                db.commit(&mut family, trans, None);
            }
            return Ok(());
        }
        let mut person: Person = db.get_from_handle(person)?;
        person.add_event_ref(reference);
        db.set_birth_death_index(&mut person)?;
        db.commit(&mut person, trans, None);
        Ok(())
    }

    /// Add the lines chosen that are of the person, not of an event.
    fn person(&mut self, db: &mut DbGeneric, trans: &mut DbTxn, side: &Side) -> Done {
        let theirs: Person = self.theirs.db.get_from_handle(&side.theirs)?;
        let handle = self.people.get(&side.theirs).cloned().unwrap_or_default();
        let mut person: Person = db.get_from_handle(&handle)?;
        let before = person.clone();
        let private = self.hides_more(db, &side.theirs)?;
        if self.wants(&side.theirs, &Part::Name) {
            let mut name = own_name(&theirs.primary_name, self.comparison.surnames);
            name.private |= private;
            person.alternate_names.push(name);
            self.added.facts += 1;
        }
        for (index, attribute) in theirs.attribute_list.iter().enumerate() {
            if self.wants(&side.theirs, &Part::Attribute(index)) {
                let mut attribute = attribute.clone();
                attribute.citation_list.clear();
                attribute.note_list.clear();
                attribute.private |= private;
                person.attribute_list.push(attribute);
                self.added.facts += 1;
            }
        }
        for note in &theirs.note_list {
            if self.wants(&side.theirs, &Part::Note(note.clone())) {
                let note = self.copy_note(db, trans, note, private)?;
                person.note_list.extend(note);
                self.added.facts += 1;
            }
        }
        for media in self.images_of(&side.theirs) {
            let private = private || image_is_private(&theirs.media_list, &media);
            if let Some(media) = self.media(db, trans, &media)? {
                refer(person.media_list_mut(), media, private);
                self.added.images += 1;
            }
        }
        if person != before {
            let citation = self.citation(db, trans, side, &name_and_years(side), false)?;
            cite(&mut person.citation_list, citation);
            db.commit(&mut person, trans, None);
        }
        Ok(())
    }

    fn run(&mut self, db: &mut DbGeneric, trans: &mut DbTxn) -> Done {
        self.add_people(db, trans)?;
        self.link(db, trans)?;
        let comparison = self.comparison;
        for side in comparison.common.iter().chain(&comparison.absent) {
            if !self.people.contains_key(&side.theirs) {
                continue;
            }
            self.person(db, trans, side)?;
            let mut events: Vec<&Handle> = Vec::new();
            for row in &side.rows {
                if let Offer::Take(id) = &row.offer
                    && id.0 != side.theirs
                    && !matches!(id.1, Part::Tie(_))
                    && self.choice.rows.contains(id)
                    && !events.contains(&&id.0)
                {
                    events.push(&id.0);
                }
            }
            for event in events {
                self.event(db, trans, side, event)?;
            }
        }
        Ok(())
    }
}

/// Add what the user chose from the tree of `owner`, in one transaction. What was added, and the transaction's name; `None` when nothing was chosen.
pub fn add(
    db: &mut DbGeneric,
    theirs: &OtherTree,
    comparison: &Comparison,
    choice: &Choice,
    owner: &str,
) -> Result<Option<(Added, String)>, SaveError> {
    let done = add_and_tell(db, theirs, comparison, choice, owner)?;
    Ok(done.map(|(added, name, _)| (added, name)))
}

/// What was added, the transaction's name, and who the people of theirs are now in the user's tree.
pub(crate) type Told = (Added, String, HashMap<Handle, Handle>);

/// [`add`], which says too who each person of theirs is in the user's tree.
pub(crate) fn add_and_tell(
    db: &mut DbGeneric,
    theirs: &OtherTree,
    comparison: &Comparison,
    choice: &Choice,
    owner: &str,
) -> Result<Option<Told>, SaveError> {
    let Some(prepared) = Prepared::new(db, theirs, comparison, choice, owner)? else {
        return Ok(None);
    };
    let msg = of_name(&tr("Take from the family tree of %s"), owner);
    let done = with_files(db, &msg, |db, trans| {
        prepared.add(db, trans, HashMap::new())
    })?;
    Ok(Some((done.added, msg, done.people)))
}

/// What the user chose, its images read, before the transaction that adds it.
pub(crate) struct Prepared<'a>(Adding<'a>);

/// What [`Prepared::add`] did.
pub(crate) struct Taken {
    pub added: Added,
    /// Who the people of theirs are now in the user's tree.
    pub people: HashMap<Handle, Handle>,
    /// The media of theirs in the user's tree.
    pub media: HashMap<Handle, Handle>,
}

impl<'a> Prepared<'a> {
    /// `None` when nothing was chosen.
    pub(crate) fn new(
        db: &DbGeneric,
        theirs: &'a OtherTree,
        comparison: &'a Comparison,
        choice: &'a Choice,
        owner: &'a str,
    ) -> Result<Option<Self>, SaveError> {
        if choice.people.is_empty() && choice.rows.is_empty() {
            return Ok(None);
        }
        let mut adding = Adding {
            theirs,
            comparison,
            choice,
            owner,
            source: None,
            citations: HashMap::new(),
            sources: None,
            copied_citations: HashMap::new(),
            places: HashMap::new(),
            new_places: HashMap::new(),
            media: HashMap::new(),
            done_media: HashMap::new(),
            by_file: HashMap::new(),
            people: comparison
                .pairs
                .iter()
                .map(|(one, other)| (one.clone(), other.clone()))
                .collect(),
            added: Added::default(),
        };
        let chosen: Vec<&RowId> = choice.rows.iter().collect();
        adding.read_images(db, &chosen)?;
        Ok(Some(Prepared(adding)))
    }

    /// Add it. `by_file`: the media the transaction has already added, by the checksum of their file.
    pub(crate) fn add(
        mut self,
        db: &mut DbGeneric,
        trans: &mut DbTxn,
        by_file: HashMap<String, Handle>,
    ) -> Result<Taken, SaveError> {
        self.0.by_file = by_file;
        self.0.run(db, trans)?;
        Ok(Taken {
            added: self.0.added,
            people: self.0.people,
            media: self.0.done_media,
        })
    }
}
