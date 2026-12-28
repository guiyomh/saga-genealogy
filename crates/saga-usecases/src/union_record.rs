//! The record of a union, a marriage, a PACS or any other, is about both spouses: who shares the frame drawn on its image (a Saga addition, `port/notes.md`, M9).

use saga_calc::ReadDb;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::tagbase::TagBase;

use crate::record_image::record_tag;

/// Whether the media has the tag "Record", which tells a record from a photograph when no citation does.
fn is_tagged(db: &dyn ReadDb, media: &str) -> bool {
    let media = db.get_media_from_handle(media);
    media.is_ok_and(|m| record_tag(db).is_some_and(|tag| m.get_tag_list().contains(&tag)))
}

/// The families the image is a record of: a citation it illustrates proves the family or one of its events, or it is attached to one of these itself with the tag "Record".
fn families(db: &dyn ReadDb, media: &str) -> Vec<Family> {
    let mut handles: Vec<Handle> = Vec::new();
    let mut proofs: Vec<Handle> = db
        .find_backlink_handles(media, Some(&["Citation"]))
        .into_iter()
        .map(|(_, citation)| citation)
        .collect();
    if is_tagged(db, media) {
        proofs.push(media.to_owned());
    }
    for proof in proofs {
        for (class, subject) in db.find_backlink_handles(&proof, Some(&["Event", "Family"])) {
            if class == "Family" {
                handles.push(subject);
            } else {
                let of_event = db.find_backlink_handles(&subject, Some(&["Family"]));
                handles.extend(of_event.into_iter().map(|(_, family)| family));
            }
        }
    }
    handles.sort();
    handles.dedup();
    handles
        .iter()
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .collect()
}

/// The other spouse of the union whose record `media` is. `None` for a photograph, attached to the union without a citation nor the tag "Record", where each face has its own frame, and when the image has the records of several unions of either spouse: which one a frame is on is not known then.
pub fn spouse_on_record(db: &dyn ReadDb, media: &str, person: &str) -> Option<Handle> {
    let families = families(db, media);
    let only_union = |person: &str| -> Option<Handle> {
        let mut spouses = families.iter().filter_map(|family| {
            let (father, mother) = (family.get_father_handle(), family.get_mother_handle());
            if father.is_some_and(|h| h == person) {
                Some(mother)
            } else if mother.is_some_and(|h| h == person) {
                Some(father)
            } else {
                None
            }
        });
        let spouse = spouses.next()?;
        match spouses.next() {
            Some(_) => None,
            None => spouse.filter(|h| !h.is_empty()).cloned(),
        }
    };
    let spouse = only_union(person)?;
    only_union(&spouse).map(|_| spouse)
}
