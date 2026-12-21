//! Compares `saga_date::gcalendar` with gramps/gen/lib/gcalendar.py on the table that `port/tools/oracle/gcalendar_fixture.py` produced from Gramps 6.0.8.

use saga_date::gcalendar::{self, Ymd};

const FIXTURE: &str = include_str!("data/gcalendar.tsv");

type ToYmd = fn(i64) -> Ymd;
type ToSdn = fn(i64, i64, i64) -> i64;

fn french_ymd(sdn: i64) -> Ymd {
    gcalendar::french_ymd(sdn, false).expect("unrestricted")
}

fn french_sdn(y: i64, m: i64, d: i64) -> i64 {
    gcalendar::french_sdn(y, m, d, false).expect("unrestricted")
}

const CALENDARS: [(&str, ToYmd, ToSdn); 7] = [
    (
        "gregorian",
        gcalendar::gregorian_ymd,
        gcalendar::gregorian_sdn,
    ),
    ("julian", gcalendar::julian_ymd, gcalendar::julian_sdn),
    ("hebrew", gcalendar::hebrew_ymd, gcalendar::hebrew_sdn),
    ("french", french_ymd, french_sdn),
    ("persian", gcalendar::persian_ymd, gcalendar::persian_sdn),
    ("islamic", gcalendar::islamic_ymd, gcalendar::islamic_sdn),
    ("swedish", gcalendar::swedish_ymd, gcalendar::swedish_sdn),
];

fn parse_ymd(cell: &str) -> Ymd {
    // Years may be negative: "-1976-10-21".
    let (sign, rest) = cell.strip_prefix('-').map_or((1, cell), |rest| (-1, rest));
    let parts: Vec<i64> = rest
        .split('-')
        .map(|p| p.parse().expect("number"))
        .collect();
    (sign * parts[0], parts[1], parts[2])
}

#[test]
fn gcalendar_matches_gramps() {
    let mut rows = 0;
    let mut failures = Vec::new();
    for line in FIXTURE.lines().skip(1) {
        let cells: Vec<&str> = line.split('\t').collect();
        let sdn: i64 = cells[0].parse().expect("sdn");
        for (i, (name, to_ymd, to_sdn)) in CALENDARS.iter().enumerate() {
            let expected_ymd = parse_ymd(cells[1 + 2 * i]);
            let expected_sdn: i64 = cells[2 + 2 * i].parse().expect("sdn");
            let ymd = to_ymd(sdn);
            let back = to_sdn(expected_ymd.0, expected_ymd.1, expected_ymd.2);
            if ymd != expected_ymd || back != expected_sdn {
                failures.push(format!(
                    "{name} sdn {sdn}: ymd {ymd:?} (Gramps {expected_ymd:?}), back {back} (Gramps {expected_sdn})"
                ));
            }
        }
        rows += 1;
    }
    assert!(rows > 3000, "fixture has {rows} rows");
    assert!(
        failures.is_empty(),
        "{} mismatches, first: {:#?}",
        failures.len(),
        &failures[..failures.len().min(10)]
    );
}
