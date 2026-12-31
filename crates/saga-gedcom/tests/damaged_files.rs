//! Files that are not what they should be: a GEDCOM file cut short or with bytes changed is refused or read as far as it makes sense, and never stops Saga. The changes are drawn from a fixed seed, so a failure can be run again.

use std::path::PathBuf;

use saga_db::DbGeneric;
use saga_db::dbconst::ALL_KEYS;
use saga_gedcom::importgedcom::{GedcomOptions, import_data_with};
use saga_gedcom::importgeneweb;

/// A GeneWeb file with every kind of line that Saga reads.
const GENEWEB: &str = "encoding: utf-8
fam Martin Jean (Jean_le_Grand) {Jehan} #nick Jeannot [*:Comte:Laon:1880::3] 12/3/1850 #bp Laon 1850..1911 #buri 1911 #rp Laon +3/5/1875 #mp Laon Lef&egrave;vre &#xC9;lise 0(printemps) k1911
wit m: Petit Luc
src Registre
comm A comment
csrc Census
cbp Laon
fevt
#marr 3/5/1875 #p Laon #s Registre
wit f: Petit Anne
note A fine day
#sep
end fevt
beg
- h Paul #occu Charron 12/2/3F
- f Louise Durand 29/2/1875 9223372036854775807
- f Anne 1/1/-9223372036854775808H
end

rel Martin Jean
beg
- godp: Petit Luc
end

notes Martin Jean
beg
A note
end notes

pevt Martin Paul.1
#bapt 1850|1851 #c Unknown
wit m: #godp Petit Luc ?1820 od
#Own_event 5/7/5610H..6/7/5610H
note A note
end pevt

page-ext Laon
A page
end page-ext
";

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
fn a_damaged_gedcom_file_never_stops_saga() {
    let dir = std::env::temp_dir().join(format!("saga-damaged-gedcom-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("damaged.ged");
    let sources = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/witnesses/witnesses.ged"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../upstream/example/gedcom/sample.ged"),
    ];
    let mut draw = Draw(0x5A6A_2026_1227_0001);
    for source in sources {
        let data = std::fs::read(&source).unwrap();
        for _ in 0..150 {
            std::fs::write(&file, damaged(&data, &mut draw)).unwrap();
            let mut db = DbGeneric::new();
            // Read or refused: both are answers.
            let _ = import_data_with(&mut db, &file.to_string_lossy(), GedcomOptions::default());
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_damaged_geneweb_file_never_stops_saga() {
    let dir = std::env::temp_dir().join(format!("saga-damaged-geneweb-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("damaged.gw");
    let mut draw = Draw(0x5A6A_2026_1231_0001);
    for _ in 0..300 {
        std::fs::write(&file, damaged(GENEWEB.as_bytes(), &mut draw)).unwrap();
        let mut db = DbGeneric::new();
        let outcome = importgeneweb::import_data(&mut db, &file.to_string_lossy());
        // Read, or refused and then nothing is left of it.
        if outcome.info.is_none() {
            for key in ALL_KEYS {
                assert_eq!(db.get_number_of(key), 0, "{key:?}");
            }
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
