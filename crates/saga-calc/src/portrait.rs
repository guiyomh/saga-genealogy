//! The photo that stands for a person: which of their media it is, for the sheet, the tree, the charts and the books. A Saga addition: Gramps takes the first media of the gallery (`write_person` of its relationship view).

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::AttributeRoot;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::dbread::ReadDb;
use crate::records::Word;

/// The attribute of a person's reference to a photo that is not to stand for them: it stays with their photos.
pub const NOT_THE_PORTRAIT: Word = Word {
    en: "Not the portrait",
    fr: "Pas le portrait",
};

/// Whether the user took this photo off as the portrait.
pub fn is_passed_over(media_ref: &MediaRef) -> bool {
    let mut attributes = media_ref.get_attribute_list().iter();
    attributes.any(|a| NOT_THE_PORTRAIT.is(&a.get_type().xml_str()))
}

/// Whether a media object is the image of a record: a citation refers to it.
pub fn is_record(db: &dyn ReadDb, media: &str) -> bool {
    !db.find_backlink_handles(media, Some(&["Citation"]))
        .is_empty()
}

/// The media that may stand for a person, the first one before the others: theirs, in their order, without the images of records (a frame drawn on one does not make it a portrait) nor those taken off.
pub fn candidates<'a>(
    db: &'a dyn ReadDb,
    person: &'a Person,
) -> impl Iterator<Item = &'a MediaRef> + 'a {
    person
        .media_list
        .iter()
        .filter(|r| !is_passed_over(r))
        .filter(move |r| r.r#ref.as_deref().is_some_and(|h| !is_record(db, h)))
}
