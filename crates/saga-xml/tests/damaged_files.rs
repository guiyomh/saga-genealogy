//! Files that are not what they should be: a Gramps XML file cut short or with bytes changed is refused or read as far as it makes sense, and never stops Saga. The changes are drawn from a fixed seed, so a failure can be run again.

use std::path::PathBuf;

use saga_db::DbGeneric;
use saga_xml::importxml::{ImportOptions, import_bytes};

/// xorshift64: enough to draw the changes, and the same on every run.
struct Draw(u64);

impl Draw {
    fn next(&mut self, below: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % below.max(1) as u64) as usize
    }
}

/// `data` with a few bytes changed, some lines doubled or dropped, or its end cut.
fn damaged(data: &[u8], draw: &mut Draw) -> Vec<u8> {
    let mut data = data.to_vec();
    match draw.next(4) {
        0 => data.truncate(draw.next(data.len())),
        1 => {
            for _ in 0..=draw.next(8) {
                let at = draw.next(data.len());
                data[at] = draw.next(256) as u8;
            }
        }
        2 => {
            let (from, to) = (draw.next(data.len()), draw.next(data.len()));
            let (from, to) = (from.min(to), from.max(to));
            let part = data[from..to].to_vec();
            let at = draw.next(data.len());
            data.splice(at..at, part);
        }
        _ => {
            let (from, to) = (draw.next(data.len()), draw.next(data.len()));
            data.drain(from.min(to)..from.max(to));
        }
    }
    data
}

#[test]
fn a_damaged_xml_file_never_stops_saga() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gramps/data.gramps");
    let data = std::fs::read(source).unwrap();
    let mut draw = Draw(0x5A6A_2026_1227_0002);
    for _ in 0..120 {
        let mut db = DbGeneric::new();
        // Read or refused: both are answers.
        let _ = import_bytes(
            &mut db,
            "damaged.gramps",
            &damaged(&data, &mut draw),
            0.0,
            &ImportOptions::default(),
        );
    }
}
