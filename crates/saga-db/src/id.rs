//! Port of gramps/gen/utils/id.py
//!
//! `create_id` makes the handles of new objects. `set_det_id` switches to Gramps' deterministic handles, which its tests and Saga's oracle use: a counter, written twice in hexadecimal.
//!
//! Deviation: the state is per thread, not per process, so that tests running in parallel each get their own sequence (`port/notes.md`, M3).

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

/// `SAGA_UUID` (gramps/gen/const.py).
pub const SAGA_UUID: [u8; 16] = [
    0x51, 0x6c, 0xd0, 0x10, 0x5a, 0x41, 0x47, 0x0f, 0x99, 0xf8, 0xeb, 0x22, 0xf1, 0x09, 0x8a, 0xd6,
];

/// `create_uid(handle)`: `uuid.uuid5(SAGA_UUID, handle)` for a handle that is not empty, else `uuid.uuid4()`, as 32 upper case hexadecimal digits.
pub fn create_uid(handle: Option<&str>) -> String {
    let mut bytes = [0u8; 16];
    match handle.filter(|h| !h.is_empty()) {
        Some(handle) => {
            let mut data = SAGA_UUID.to_vec();
            data.extend_from_slice(handle.as_bytes());
            bytes.copy_from_slice(&sha1(&data)[..16]);
            bytes[6] = (bytes[6] & 0x0f) | 0x50;
        }
        None => {
            bytes[..8].copy_from_slice(&random_u63().to_be_bytes());
            bytes[8..].copy_from_slice(&random_u63().to_be_bytes());
            bytes[0] ^= (random_u63() >> 7) as u8;
            bytes[8] ^= (random_u63() >> 7) as u8;
            bytes[6] = (bytes[6] & 0x0f) | 0x40;
        }
    }
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    bytes.iter().map(|b| format!("{b:02X}")).collect()
}

/// SHA-1 (FIPS 180-4), which `uuid.uuid5` hashes with.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [
        0x6745_2301,
        0xefcd_ab89,
        0x98ba_dcfe,
        0x1032_5476,
        0xc3d2_e1f0,
    ];
    let mut message = data.to_vec();
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in message.chunks(64) {
        let mut w = [0u32; 80];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a82_7999),
                20..=39 => (b ^ c ^ d, 0x6ed9_eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1b_bcdc),
                _ => (b ^ c ^ d, 0xca62_c1d6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    let mut out = [0u8; 20];
    for (chunk, word) in out.chunks_mut(4).zip(h) {
        chunk.copy_from_slice(&word.to_be_bytes());
    }
    out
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

    /// `uuid.uuid5(SAGA_UUID, handle).hex.upper()`, as Python gives it.
    #[test]
    fn create_uid_from_handle() {
        assert_eq!(
            create_uid(Some("0000000100000001")),
            "33C505AE24045D808D634CB83EF65027"
        );
        assert_eq!(create_uid(Some("a")), "AEBE351B24765434B206E73EA444C8B2");
        assert_eq!(
            create_uid(Some("é handle")),
            "1D99A42D26AE59F08C77F0FD60B77353"
        );
        assert_eq!(
            create_uid(Some(&"x".repeat(100))),
            "44E13110A0CE5A198EDA9041BD73821C"
        );
    }

    /// `uuid.uuid4()`: version 4, RFC 4122 variant, and a new one each time.
    #[test]
    fn create_uid_without_handle() {
        for handle in [None, Some("")] {
            let uid = create_uid(handle);
            assert_eq!(uid.len(), 32);
            assert_eq!(&uid[12..13], "4");
            // The variant is the two high bits of this digit, `10`: 8, 9, A or B.
            let digit = u8::from_str_radix(&uid[16..17], 16).unwrap();
            assert_eq!(digit & 0b1100, 0b1000);
            assert_ne!(uid, create_uid(None));
        }
    }

    #[test]
    fn sha1_test_vectors() {
        let hex = |d: [u8; 20]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        assert_eq!(
            hex(sha1(b"abc")),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(hex(sha1(b"")), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
    }
}
