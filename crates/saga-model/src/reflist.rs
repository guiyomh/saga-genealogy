//! The list operations that the mixins holding secondary objects share in Gramps (`AttributeRootBase`, `MediaBase`, `EventBase`…), written once.

use crate::baseobj::{Equivalence, Handle};
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;

/// `_merge_<x>_list`: each object of `acquisition` is merged into the first object of the list that is equal to it, dropped when one is identical, and appended otherwise. Only the objects the list held before the merge are compared, as Gramps loops over a copy of it.
pub fn merge_list<T: SecondaryObject + Clone>(list: &mut Vec<T>, acquisition: &[T]) {
    let original = list.len();
    for addendum in acquisition {
        let mut found = false;
        for item in list.iter_mut().take(original) {
            match item.is_equivalent(addendum) {
                Equivalence::Identical => {
                    found = true;
                    break;
                }
                Equivalence::Equal => {
                    item.merge(addendum);
                    found = true;
                    break;
                }
                Equivalence::Different => {}
            }
        }
        if !found {
            list.push(addendum.clone());
        }
    }
}

/// Where the reference that already points to the new handle is: in the list, or taken out of it, as Gramps keeps the Python object after `pop`.
enum NewRef<T> {
    InList(usize),
    Detached(T),
}

/// `MediaBase.replace_media_references` and `EventBase._replace_event_references`: point the references to `old_handle` at `new_handle`, and drop each one that is identical or equal to the first reference already pointing at `new_handle` (merging it into that one when equal).
///
/// Kept from Gramps: when `old_handle` and `new_handle` are the same, the first reference to it is compared with itself and dropped; later ones are compared with that dropped reference.
pub fn replace_references<T: SecondaryObject + RefBase + Clone>(
    list: &mut Vec<T>,
    old_handle: &str,
    new_handle: &str,
) {
    replace_references_with(list, old_handle, new_handle, |_| {});
}

/// [`replace_references`], calling `on_remove` with the position of each reference it drops, as `Person._replace_handle_reference` shifts its birth and death indexes there.
pub fn replace_references_with<T: SecondaryObject + RefBase + Clone>(
    list: &mut Vec<T>,
    old_handle: &str,
    new_handle: &str,
    mut on_remove: impl FnMut(usize),
) {
    let mut refs_list: Vec<Option<Handle>> = list.iter().map(|r| r.reference().cloned()).collect();
    let mut new_ref = refs_list
        .iter()
        .position(|r| r.as_deref() == Some(new_handle))
        .map(NewRef::<T>::InList);
    let n_replace = refs_list
        .iter()
        .filter(|r| r.as_deref() == Some(old_handle))
        .count();
    for _ in 0..n_replace {
        let Some(idx) = refs_list
            .iter()
            .position(|r| r.as_deref() == Some(old_handle))
        else {
            break;
        };
        list[idx].set_reference_handle(Some(new_handle.to_owned()));
        refs_list[idx] = Some(new_handle.to_owned());
        let Some(holder) = new_ref.as_mut() else {
            continue;
        };
        let equi = match holder {
            NewRef::InList(i) => list[*i].is_equivalent(&list[idx]),
            NewRef::Detached(obj) => obj.is_equivalent(&list[idx]),
        };
        if equi == Equivalence::Different {
            continue;
        }
        if equi == Equivalence::Equal {
            let item = list[idx].clone();
            match holder {
                NewRef::InList(i) => list[*i].merge(&item),
                NewRef::Detached(obj) => obj.merge(&item),
            }
        }
        let removed = list.remove(idx);
        refs_list.remove(idx);
        on_remove(idx);
        if let NewRef::InList(i) = holder {
            if *i == idx {
                *holder = NewRef::Detached(removed);
            } else if idx < *i {
                *i -= 1;
            }
        }
    }
}
