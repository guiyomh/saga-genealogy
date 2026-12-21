//! Port of gramps/gen/utils/id.py
//!
//! `create_id` makes the handles of new objects. `set_det_id` switches to Gramps' deterministic handles, which its tests and Saga's oracle use: a counter, written twice in hexadecimal.
//!
//! Deviation: the state is per thread, not per process, so that tests running in parallel each get their own sequence (`port/notes.md`, M3). `create_uid` is not ported: nothing in the file formats uses it.

use std::cell::Cell;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use crate::clock;

thread_local! {
    /// `_det_id` and `_rand` when deterministic.
    static DET: Cell<Option<u64>> = const { Cell::new(None) };
}

/// A random integer in `0..=sys.maxsize`, as `_rand.randint(0, sys.maxsize)`.
fn random_u63() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u64(clock::time().to_bits());
    hasher.finish() & (i64::MAX as u64)
}

/// `create_id`.
pub fn create_id() -> String {
    if let Some(n) = DET.with(Cell::get) {
        let n = n + 1;
        DET.with(|d| d.set(Some(n)));
        return format!("{n:08x}{n:08x}");
    }
    format!(
        "{:08x}{:08x}",
        (clock::time() * 10000.0) as i64,
        random_u63()
    )
}

/// `set_det_id(val)`: deterministic handles from 1 on, or random ones again.
pub fn set_det_id(val: bool) {
    DET.with(|d| d.set(val.then_some(0)));
}

/// `random.random()` as text, for `DbGeneric._add_base`: a float in `[0, 1)`.
pub(crate) fn random_float_string() -> String {
    let x = (random_u63() >> 10) as f64 / (1u64 << 53) as f64;
    format!("{x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn det_ids_count_from_one() {
        set_det_id(true);
        assert_eq!(create_id(), "0000000100000001");
        assert_eq!(create_id(), "0000000200000002");
        set_det_id(true);
        assert_eq!(create_id(), "0000000100000001");
        set_det_id(false);
        assert!(create_id().len() >= 16);
    }
}
