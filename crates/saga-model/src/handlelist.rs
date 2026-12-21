//! The list operations that `CitationBase`, `NoteBase` and `TagBase` share in Gramps, written once.

use crate::baseobj::Handle;

/// `add_*`: append the handle unless it is there; whether it was added.
pub fn add(list: &mut Vec<Handle>, handle: Handle) -> bool {
    if list.contains(&handle) {
        return false;
    }
    list.push(handle);
    true
}

/// `remove_*_references`: remove the first occurrence of each handle of `handles`.
pub fn remove_each(list: &mut Vec<Handle>, handles: &[Handle]) {
    for handle in handles {
        if let Some(i) = list.iter().position(|h| h == handle) {
            list.remove(i);
        }
    }
}

/// `replace_*_references`: replace every occurrence of `old` with `new`, or drop it when `new` is already in the list (Python truth value: an empty `new` counts as absent).
pub fn replace(list: &mut Vec<Handle>, old: &str, new: &str) {
    let mut refs_list = list.clone();
    let new_ref = list.iter().any(|h| h == new) && !new.is_empty();
    let n_replace = refs_list.iter().filter(|h| *h == old).count();
    for _ in 0..n_replace {
        let Some(idx) = refs_list.iter().position(|h| h == old) else {
            break;
        };
        if new_ref {
            list.remove(idx);
            refs_list.remove(idx);
        } else {
            list[idx] = new.to_owned();
            // Gramps does not update `refs_list` here, so the next search finds the same index: every later occurrence keeps its old handle.
        }
    }
}
