//! Port of gramps/gen/proxy/private.py: a proxy that hides every object and every part of an object marked private.
//!
//! Gramps reads the objects a sanitized object refers to with the wrapped database's `get_<type>_from_handle`, which raises `HandleError` for an unknown handle and returns `None` for an object a proxy below hides; Saga's `ReadDb` gives an error for both, so a reference to an unknown object is dropped as a hidden one is (where Gramps raises). `find_backlink_handles` skips a referring class it does not know, where Gramps raises `NotImplementedError` (no class of the reference map is unknown to it). Kept from Gramps: `iter_people` and the other iterators of `ProxyDbBase` give the wrapped database's objects as they are, not sanitized; the predicates read the base database, not the wrapped one; a note is given as it is. See `port/notes.md`, M6.

use saga_db::DbError;
use saga_model::address::Address;
use saga_model::addressbase::AddressBase;
use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::family::Family;
use saga_model::ldsord::LdsOrd;
use saga_model::ldsordbase::LdsOrdBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::urlbase::UrlBase;

use crate::dbread::ReadDb;
use crate::proxy::proxybase::{ProxyDbBase, hidden};

/// `PrivateProxyDb`: the wrapped database without what is marked private.
#[derive(Clone, Copy)]
pub struct PrivateProxyDb<'a> {
    db: &'a dyn ReadDb,
}

impl std::fmt::Debug for PrivateProxyDb<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PrivateProxyDb").finish_non_exhaustive()
    }
}

impl<'a> PrivateProxyDb<'a> {
    /// `PrivateProxyDb(db)`.
    pub fn new(db: &'a dyn ReadDb) -> Self {
        PrivateProxyDb { db }
    }
}

/// `obj and not obj.get_privacy()` for an object read from a database.
fn public<T>(obj: Result<T, DbError>, private: impl Fn(&T) -> bool) -> Option<T> {
    obj.ok().filter(|obj| !private(obj))
}

fn shows_person(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_person_from_handle(handle), |o| o.private).is_some()
}

fn shows_family(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_family_from_handle(handle), |o| o.private).is_some()
}

fn shows_event(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_event_from_handle(handle), |o| o.private).is_some()
}

fn shows_source(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_source_from_handle(handle), |o| o.private).is_some()
}

fn shows_place(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_place_from_handle(handle), |o| o.private).is_some()
}

fn shows_media(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_media_from_handle(handle), |o| o.private).is_some()
}

fn shows_repository(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_repository_from_handle(handle), |o| o.private).is_some()
}

fn shows_note(db: &dyn ReadDb, handle: &str) -> bool {
    public(db.get_note_from_handle(handle), |o| o.private).is_some()
}

/// `copy_media_ref_list`.
fn copy_media_ref_list(db: &dyn ReadDb, original: &[MediaRef], clean: &mut impl MediaBase) {
    for media_ref in original {
        if !media_ref.private && shows_media(db, media_ref.r#ref.as_deref().unwrap_or_default()) {
            clean.add_media_reference(sanitize_media_ref(db, media_ref));
        }
    }
}

/// `copy_citation_ref_list`: the citations that are public and cite a public source.
fn copy_citation_ref_list(db: &dyn ReadDb, original: &[Handle], clean: &mut impl CitationBase) {
    for citation_handle in original {
        if let Some(citation) = public(db.get_citation_from_handle(citation_handle), |o| o.private)
            && shows_source(db, citation.source_handle.as_deref().unwrap_or_default())
        {
            clean.add_citation(citation_handle.clone());
        }
    }
}

/// `copy_notes`.
fn copy_notes(db: &dyn ReadDb, original: &[Handle], clean: &mut impl NoteBase) {
    for note_handle in original {
        if shows_note(db, note_handle) {
            clean.add_note(note_handle.clone());
        }
    }
}

/// `copy_associations`.
fn copy_associations(db: &dyn ReadDb, original: &Person, clean: &mut Person) {
    let mut new_person_ref_list = Vec::new();
    for person_ref in &original.person_ref_list {
        if !person_ref.private && shows_person(db, person_ref.r#ref.as_deref().unwrap_or_default())
        {
            new_person_ref_list.push(sanitize_person_ref(db, person_ref));
        }
    }
    clean.set_person_ref_list(new_person_ref_list);
}

/// `copy_attributes`.
fn copy_attributes(
    db: &dyn ReadDb,
    original: &[Attribute],
    clean: &mut impl AttributeRootBase<Attr = Attribute>,
) {
    for attribute in original {
        if !attribute.private {
            let mut new_attribute = Attribute::new();
            new_attribute.r#type = attribute.r#type.clone();
            new_attribute.value = attribute.value.clone();
            copy_notes(db, &attribute.note_list, &mut new_attribute);
            copy_citation_ref_list(db, &attribute.citation_list, &mut new_attribute);
            clean.add_attribute(new_attribute);
        }
    }
}

/// `copy_srcattributes`.
fn copy_srcattributes(
    original: &[SrcAttribute],
    clean: &mut impl AttributeRootBase<Attr = SrcAttribute>,
) {
    for attribute in original {
        if !attribute.private {
            let mut new_attribute = SrcAttribute::new();
            new_attribute.r#type = attribute.r#type.clone();
            new_attribute.value = attribute.value.clone();
            clean.add_attribute(new_attribute);
        }
    }
}

/// `copy_urls`.
fn copy_urls(original: &[saga_model::url::Url], clean: &mut impl UrlBase) {
    for url in original {
        if !url.private {
            clean.add_url(url.clone());
        }
    }
}

/// `copy_lds_ords`.
fn copy_lds_ords(db: &dyn ReadDb, original: &[LdsOrd], clean: &mut impl LdsOrdBase) {
    for lds_ord in original {
        if !lds_ord.private {
            clean.add_lds_ord(sanitize_lds_ord(db, lds_ord));
        }
    }
}

/// `copy_addresses`.
fn copy_addresses(db: &dyn ReadDb, original: &[Address], clean: &mut impl AddressBase) {
    for address in original {
        if !address.private {
            clean.add_address(sanitize_address(db, address));
        }
    }
}

/// `sanitize_lds_ord`.
fn sanitize_lds_ord(db: &dyn ReadDb, lds_ord: &LdsOrd) -> LdsOrd {
    let mut new_lds_ord = LdsOrd::new();
    new_lds_ord.r#type = lds_ord.r#type;
    new_lds_ord.status = lds_ord.status;
    new_lds_ord.temple = lds_ord.temple.clone();
    if let Some(fam_handle) = lds_ord.famc.as_deref().filter(|h| !h.is_empty())
        && shows_family(db, fam_handle)
    {
        new_lds_ord.famc = Some(fam_handle.to_owned());
    }
    new_lds_ord.date = lds_ord.date.clone();
    if !lds_ord.place.is_empty() && shows_place(db, &lds_ord.place) {
        new_lds_ord.place = lds_ord.place.clone();
    }
    copy_citation_ref_list(db, &lds_ord.citation_list, &mut new_lds_ord);
    copy_notes(db, &lds_ord.note_list, &mut new_lds_ord);
    new_lds_ord
}

/// `sanitize_address`.
fn sanitize_address(db: &dyn ReadDb, address: &Address) -> Address {
    let mut new_address = Address::new();
    new_address.street = address.street.clone();
    new_address.locality = address.locality.clone();
    new_address.city = address.city.clone();
    new_address.county = address.county.clone();
    new_address.state = address.state.clone();
    new_address.country = address.country.clone();
    new_address.postal = address.postal.clone();
    new_address.phone = address.phone.clone();
    new_address.date = address.date.clone();
    copy_citation_ref_list(db, &address.citation_list, &mut new_address);
    copy_notes(db, &address.note_list, &mut new_address);
    new_address
}

/// `sanitize_name`.
fn sanitize_name(db: &dyn ReadDb, name: &Name) -> Name {
    let mut new_name = Name::new();
    new_name.group_as = name.group_as.clone();
    new_name.sort_as = name.sort_as;
    new_name.display_as = name.display_as;
    new_name.call = name.call.clone();
    new_name.nick = name.nick.clone();
    new_name.famnick = name.famnick.clone();
    new_name.r#type = name.r#type.clone();
    new_name.first_name = name.first_name.clone();
    new_name.suffix = name.suffix.clone();
    new_name.title = name.title.clone();
    new_name.date = name.date.clone();
    new_name.surname_list = name.surname_list.clone();
    copy_citation_ref_list(db, &name.citation_list, &mut new_name);
    copy_notes(db, &name.note_list, &mut new_name);
    new_name
}

/// `sanitize_media_ref`.
fn sanitize_media_ref(db: &dyn ReadDb, media_ref: &MediaRef) -> MediaRef {
    let mut new_ref = MediaRef::new();
    new_ref.rect = media_ref.rect;
    new_ref.r#ref = media_ref.r#ref.clone();
    copy_notes(db, &media_ref.note_list, &mut new_ref);
    copy_attributes(db, &media_ref.attribute_list, &mut new_ref);
    copy_citation_ref_list(db, &media_ref.citation_list, &mut new_ref);
    new_ref
}

/// `sanitize_citation`.
pub fn sanitize_citation(db: &dyn ReadDb, citation: &Citation) -> Citation {
    let mut new_citation = Citation::new();
    new_citation.date = citation.date.clone();
    new_citation.page = citation.page.clone();
    new_citation.confidence = citation.confidence;
    new_citation.source_handle = citation.source_handle.clone();
    new_citation.saga_id = citation.saga_id.clone();
    new_citation.handle = citation.handle.clone();
    new_citation.change = citation.change;
    new_citation.tag_list = citation.tag_list.clone();
    copy_srcattributes(&citation.attribute_list, &mut new_citation);
    copy_notes(db, &citation.note_list, &mut new_citation);
    copy_media_ref_list(db, &citation.media_list, &mut new_citation);
    new_citation
}

/// `sanitize_event_ref`.
fn sanitize_event_ref(db: &dyn ReadDb, event_ref: &EventRef) -> EventRef {
    let mut new_ref = EventRef::new();
    new_ref.r#ref = event_ref.r#ref.clone();
    new_ref.role = event_ref.role.clone();
    copy_citation_ref_list(db, &event_ref.citation_list, &mut new_ref);
    copy_notes(db, &event_ref.note_list, &mut new_ref);
    copy_attributes(db, &event_ref.attribute_list, &mut new_ref);
    new_ref
}

/// The public event a reference points to, if the reference is public too.
fn public_event_ref(db: &dyn ReadDb, event_ref: &EventRef) -> bool {
    !event_ref.private && shows_event(db, event_ref.r#ref.as_deref().unwrap_or_default())
}

/// `sanitize_person`.
pub fn sanitize_person(db: &dyn ReadDb, person: &Person) -> Person {
    let mut new_person = Person::new();
    new_person.gender = person.gender;
    new_person.saga_id = person.saga_id.clone();
    new_person.handle = person.handle.clone();
    new_person.change = person.change;
    new_person.tag_list = person.tag_list.clone();

    // Copy the primary name, or the name "Private" if it is private.
    let name = &person.primary_name;
    let name = if name.private || person.private {
        let mut name = Name::new();
        let mut surn = Surname::new();
        surn.surname = saga_i18n::glocale().gettext("Private", "");
        name.surname_list = vec![surn];
        name.set_primary_surname(0);
        name
    } else {
        sanitize_name(db, name)
    };
    new_person.primary_name = name;

    // Copy the family handles that are public.
    for handle in &person.family_list {
        if shows_family(db, handle) {
            new_person.add_family_handle(handle.clone());
        }
    }

    // Copy the parent families whose reference to this person is public.
    for handle in &person.parent_family_list {
        let Some(family) = public(db.get_family_from_handle(handle), |o| o.private) else {
            continue;
        };
        for child_ref in &family.child_ref_list {
            if child_ref.r#ref == person.handle {
                if !child_ref.private {
                    new_person.add_parent_family_handle(handle.clone());
                }
                break;
            }
        }
    }

    for name in &person.alternate_names {
        if !name.private {
            new_person.add_alternate_name(sanitize_name(db, name));
        }
    }

    // Copy the event references, the birth and the death that are public.
    for event_ref in &person.event_ref_list {
        if public_event_ref(db, event_ref) {
            new_person.add_event_ref(sanitize_event_ref(db, event_ref));
        }
    }
    if let Some(event_ref) = person.get_birth_ref()
        && public_event_ref(db, event_ref)
    {
        new_person.set_birth_ref(Some(sanitize_event_ref(db, event_ref)));
    }
    if let Some(event_ref) = person.get_death_ref()
        && public_event_ref(db, event_ref)
    {
        new_person.set_death_ref(Some(sanitize_event_ref(db, event_ref)));
    }

    copy_addresses(db, &person.address_list, &mut new_person);
    copy_attributes(db, &person.attribute_list, &mut new_person);
    copy_citation_ref_list(db, &person.citation_list, &mut new_person);
    copy_urls(&person.urls, &mut new_person);
    copy_media_ref_list(db, &person.media_list, &mut new_person);
    copy_lds_ords(db, &person.lds_ord_list, &mut new_person);
    copy_notes(db, &person.note_list, &mut new_person);
    copy_associations(db, person, &mut new_person);

    new_person
}

/// `sanitize_source`.
pub fn sanitize_source(db: &dyn ReadDb, source: &Source) -> Source {
    let mut new_source = Source::new();
    new_source.author = source.author.clone();
    new_source.title = source.title.clone();
    new_source.pubinfo = source.pubinfo.clone();
    new_source.abbrev = source.abbrev.clone();
    new_source.saga_id = source.saga_id.clone();
    new_source.handle = source.handle.clone();
    new_source.change = source.change;
    new_source.tag_list = source.tag_list.clone();
    for repo_ref in &source.reporef_list {
        if !repo_ref.private && shows_repository(db, repo_ref.r#ref.as_deref().unwrap_or_default())
        {
            // `RepoRef(repo_ref)`: a copy of the whole reference.
            new_source.add_repo_reference(repo_ref.clone());
        }
    }
    copy_srcattributes(&source.attribute_list, &mut new_source);
    copy_media_ref_list(db, &source.media_list, &mut new_source);
    copy_notes(db, &source.note_list, &mut new_source);
    new_source
}

/// `sanitize_media`.
pub fn sanitize_media(db: &dyn ReadDb, media: &Media) -> Media {
    let mut new_media = Media::new();
    new_media.mime = media.mime.clone();
    new_media.path = media.path.clone();
    new_media.desc = media.desc.clone();
    new_media.saga_id = media.saga_id.clone();
    new_media.handle = media.handle.clone();
    new_media.change = media.change;
    new_media.date = media.date.clone();
    new_media.tag_list = media.tag_list.clone();
    new_media.checksum = media.checksum.clone();
    copy_citation_ref_list(db, &media.citation_list, &mut new_media);
    copy_attributes(db, &media.attribute_list, &mut new_media);
    copy_notes(db, &media.note_list, &mut new_media);
    new_media
}

/// `sanitize_place`.
pub fn sanitize_place(db: &dyn ReadDb, place: &Place) -> Place {
    let mut new_place = Place::new();
    new_place.title = place.title.clone();
    new_place.saga_id = place.saga_id.clone();
    new_place.handle = place.handle.clone();
    new_place.change = place.change;
    new_place.long = place.long.clone();
    new_place.lat = place.lat.clone();
    new_place.alt_loc = place.alt_loc.clone();
    new_place.name = place.name.clone();
    new_place.alt_names = place.alt_names.clone();
    new_place.place_type = place.place_type.clone();
    new_place.code = place.code.clone();
    new_place.placeref_list = place.placeref_list.clone();
    new_place.tag_list = place.tag_list.clone();
    copy_citation_ref_list(db, &place.citation_list, &mut new_place);
    copy_notes(db, &place.note_list, &mut new_place);
    copy_media_ref_list(db, &place.media_list, &mut new_place);
    copy_urls(&place.urls, &mut new_place);
    new_place
}

/// `sanitize_event`.
pub fn sanitize_event(db: &dyn ReadDb, event: &Event) -> Event {
    let mut new_event = Event::new();
    new_event.r#type = event.r#type.clone();
    new_event.description = event.description.clone();
    new_event.saga_id = event.saga_id.clone();
    new_event.handle = event.handle.clone();
    new_event.date = event.date.clone();
    new_event.change = event.change;
    new_event.tag_list = event.tag_list.clone();
    copy_citation_ref_list(db, &event.citation_list, &mut new_event);
    copy_notes(db, &event.note_list, &mut new_event);
    copy_media_ref_list(db, &event.media_list, &mut new_event);
    copy_attributes(db, &event.attribute_list, &mut new_event);
    // A mark about a private citation would tell that there is one.
    new_event
        .attribute_list
        .retain(|a| !crate::records::is_record_mark(a) || !a.citation_list.is_empty());
    if !event.place.is_empty() && shows_place(db, &event.place) {
        new_event.place = event.place.clone();
    }
    new_event
}

/// `sanitize_family`.
pub fn sanitize_family(db: &dyn ReadDb, family: &Family) -> Family {
    let mut new_family = Family::new();
    new_family.saga_id = family.saga_id.clone();
    new_family.handle = family.handle.clone();
    new_family.r#type = family.r#type.clone();
    new_family.change = family.change;
    new_family.tag_list = family.tag_list.clone();

    if let Some(father_handle) = family.father_handle.as_deref().filter(|h| !h.is_empty())
        && shows_person(db, father_handle)
    {
        new_family.father_handle = Some(father_handle.to_owned());
    }
    if let Some(mother_handle) = family.mother_handle.as_deref().filter(|h| !h.is_empty())
        && shows_person(db, mother_handle)
    {
        new_family.mother_handle = Some(mother_handle.to_owned());
    }

    for child_ref in &family.child_ref_list {
        if child_ref.private {
            continue;
        }
        // Gramps skips a private child only: a child it cannot read stays.
        let child = db.get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or_default());
        if matches!(child, Ok(child) if child.private) {
            continue;
        }
        let mut new_ref = ChildRef::new();
        new_ref.r#ref = child_ref.r#ref.clone();
        new_ref.frel = child_ref.frel.clone();
        new_ref.mrel = child_ref.mrel.clone();
        copy_notes(db, &child_ref.note_list, &mut new_ref);
        copy_citation_ref_list(db, &child_ref.citation_list, &mut new_ref);
        new_family.add_child_ref(new_ref);
    }

    for event_ref in &family.event_ref_list {
        if public_event_ref(db, event_ref) {
            new_family.add_event_ref(sanitize_event_ref(db, event_ref));
        }
    }

    copy_citation_ref_list(db, &family.citation_list, &mut new_family);
    copy_notes(db, &family.note_list, &mut new_family);
    copy_media_ref_list(db, &family.media_list, &mut new_family);
    copy_attributes(db, &family.attribute_list, &mut new_family);
    copy_lds_ords(db, &family.lds_ord_list, &mut new_family);
    new_family
}

/// `sanitize_repository`.
pub fn sanitize_repository(db: &dyn ReadDb, repository: &Repository) -> Repository {
    let mut new_repository = Repository::new();
    new_repository.r#type = repository.r#type.clone();
    new_repository.name = repository.name.clone();
    new_repository.saga_id = repository.saga_id.clone();
    new_repository.handle = repository.handle.clone();
    new_repository.change = repository.change;
    new_repository.tag_list = repository.tag_list.clone();
    copy_notes(db, &repository.note_list, &mut new_repository);
    copy_addresses(db, &repository.address_list, &mut new_repository);
    copy_urls(&repository.urls, &mut new_repository);
    new_repository
}

/// `sanitize_person_ref`: its privacy is kept, as in Gramps.
fn sanitize_person_ref(db: &dyn ReadDb, person_ref: &PersonRef) -> PersonRef {
    let mut new_person_ref = PersonRef::new();
    new_person_ref.r#ref = person_ref.r#ref.clone();
    new_person_ref.rel = person_ref.rel.clone();
    new_person_ref.private = person_ref.private;
    copy_citation_ref_list(db, &person_ref.citation_list, &mut new_person_ref);
    copy_notes(db, &person_ref.note_list, &mut new_person_ref);
    new_person_ref
}

macro_rules! private_methods {
    ($ty:ty, $get:ident, $get_id:ident, $include:ident, $unfiltered:ident, $sanitize:expr) => {
        fn $get(&self, handle: &str) -> Result<$ty, DbError> {
            let obj = self.db.$get(handle)?;
            if obj.private {
                return Err(hidden(handle));
            }
            Ok($sanitize(self.db, obj))
        }

        fn $get_id(&self, saga_id: &str) -> Result<Option<$ty>, DbError> {
            Ok(self
                .db
                .$get_id(saga_id)?
                .filter(|obj| !obj.private)
                .map(|obj| $sanitize(self.db, obj)))
        }

        fn $include(&self, handle: &str) -> bool {
            public(self.$unfiltered(handle), |o| o.private).is_some()
        }
    };
}

macro_rules! private_has {
    ($has:ident, $shows:ident) => {
        fn $has(&self, handle: &str) -> bool {
            $shows(self.db, handle)
        }
    };
}

impl ProxyDbBase for PrivateProxyDb<'_> {
    fn db(&self) -> &dyn ReadDb {
        self.db
    }

    private_methods!(
        Person,
        get_person_from_handle,
        get_person_from_saga_id,
        include_person,
        get_unfiltered_person,
        |db, obj: Person| sanitize_person(db, &obj)
    );
    private_methods!(
        Family,
        get_family_from_handle,
        get_family_from_saga_id,
        include_family,
        get_unfiltered_family,
        |db, obj: Family| sanitize_family(db, &obj)
    );
    private_methods!(
        Event,
        get_event_from_handle,
        get_event_from_saga_id,
        include_event,
        get_unfiltered_event,
        |db, obj: Event| sanitize_event(db, &obj)
    );
    private_methods!(
        Place,
        get_place_from_handle,
        get_place_from_saga_id,
        include_place,
        get_unfiltered_place,
        |db, obj: Place| sanitize_place(db, &obj)
    );
    private_methods!(
        Source,
        get_source_from_handle,
        get_source_from_saga_id,
        include_source,
        get_unfiltered_source,
        |db, obj: Source| sanitize_source(db, &obj)
    );
    private_methods!(
        Citation,
        get_citation_from_handle,
        get_citation_from_saga_id,
        include_citation,
        get_unfiltered_citation,
        |db, obj: Citation| sanitize_citation(db, &obj)
    );
    private_methods!(
        Media,
        get_media_from_handle,
        get_media_from_saga_id,
        include_media,
        get_unfiltered_media,
        |db, obj: Media| sanitize_media(db, &obj)
    );
    private_methods!(
        Repository,
        get_repository_from_handle,
        get_repository_from_saga_id,
        include_repository,
        get_unfiltered_repository,
        |db, obj: Repository| sanitize_repository(db, &obj)
    );
    // Nothing to sanitize in a note.
    private_methods!(
        Note,
        get_note_from_handle,
        get_note_from_saga_id,
        include_note,
        get_unfiltered_note,
        |_db, obj: Note| obj
    );

    private_has!(has_person_handle, shows_person);
    private_has!(has_family_handle, shows_family);
    private_has!(has_event_handle, shows_event);
    private_has!(has_source_handle, shows_source);
    private_has!(has_place_handle, shows_place);
    private_has!(has_repository_handle, shows_repository);
    private_has!(has_note_handle, shows_note);

    fn has_citation_handle(&self, handle: &str) -> bool {
        public(self.db.get_citation_from_handle(handle), |o| o.private).is_some()
    }

    // Gramps overrides `has_object_handle`, the old name of `has_media_handle`, so `has_media_handle` keeps the behaviour of `ProxyDbBase`.

    fn get_default_person(&self) -> Result<Option<Person>, DbError> {
        Ok(self
            .db
            .get_default_person()?
            .filter(|person| !person.private)
            .map(|person| sanitize_person(self.db, &person)))
    }

    fn get_default_handle(&self) -> Option<Handle> {
        let handle = self.db.get_default_handle()?;
        if handle.is_empty() {
            return None;
        }
        shows_person(self.db, &handle).then_some(handle)
    }

    fn find_backlink_handles(
        &self,
        handle: &str,
        include_classes: Option<&[&str]>,
    ) -> Vec<(String, Handle)> {
        let db = self.db;
        db.find_backlink_handles(handle, include_classes)
            .into_iter()
            .filter(|(class_name, handle)| match class_name.as_str() {
                "Person" => shows_person(db, handle),
                "Family" => shows_family(db, handle),
                "Event" => shows_event(db, handle),
                "Source" => shows_source(db, handle),
                "Citation" => public(db.get_citation_from_handle(handle), |o| o.private).is_some(),
                "Place" => shows_place(db, handle),
                "Media" => shows_media(db, handle),
                "Note" => shows_note(db, handle),
                "Repository" => shows_repository(db, handle),
                _ => false,
            })
            .collect()
    }
}
