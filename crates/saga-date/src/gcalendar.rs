//! Port of gramps/gen/lib/gcalendar.py
//!
//! Conversions between serial day numbers (SDN, the Julian day number at noon) and dates of the Gregorian, Julian, Hebrew, French Republican, Persian, Islamic and Swedish calendars.
//!
//! The arithmetic follows Gramps exactly, including Python floor division and modulo (`//`, `%`), and the floating point steps of the Persian and Islamic conversions.

/// A date as Gramps returns it: (year, month, day).
pub type Ymd = (i64, i64, i64);

const GRG_SDN_OFFSET: i64 = 32045;
const GRG_DAYS_PER_5_MONTHS: i64 = 153;
const GRG_DAYS_PER_4_YEARS: i64 = 1461;
const GRG_DAYS_PER_400_YEARS: i64 = 146097;

const JLN_SDN_OFFSET: i64 = 32083;
const JLN_DAYS_PER_5_MONTHS: i64 = 153;
const JLN_DAYS_PER_4_YEARS: i64 = 1461;

const HBR_HALAKIM_PER_HOUR: i64 = 1080;
const HBR_HALAKIM_PER_DAY: i64 = 25920;
const HBR_HALAKIM_PER_LUNAR_CYCLE: i64 = 29 * HBR_HALAKIM_PER_DAY + 13753;
const HBR_HALAKIM_PER_METONIC_CYCLE: i64 = HBR_HALAKIM_PER_LUNAR_CYCLE * (12 * 19 + 7);
const HBR_SDN_OFFSET: i64 = 347997;
const HBR_NEW_MOON_OF_CREATION: i64 = 31524;
const HBR_NOON: i64 = 18 * HBR_HALAKIM_PER_HOUR;
const HBR_AM3_11_20: i64 = (9 * HBR_HALAKIM_PER_HOUR) + 204;
const HBR_AM9_32_43: i64 = (15 * HBR_HALAKIM_PER_HOUR) + 589;

const HBR_SUNDAY: i64 = 0;
const HBR_MONDAY: i64 = 1;
const HBR_TUESDAY: i64 = 2;
const HBR_WEDNESDAY: i64 = 3;
const HBR_FRIDAY: i64 = 5;

const HBR_MONTHS_PER_YEAR: [i64; 19] = [
    12, 12, 13, 12, 12, 13, 12, 13, 12, 12, 13, 12, 12, 13, 12, 12, 13, 12, 13,
];
const HBR_YEAR_OFFSET: [i64; 19] = [
    0, 12, 24, 37, 49, 61, 74, 86, 99, 111, 123, 136, 148, 160, 173, 185, 197, 210, 222,
];

const FR_SDN_OFFSET: i64 = 2375474;
const FR_DAYS_PER_4_YEARS: i64 = 1461;
const FR_DAYS_PER_MONTH: i64 = 30;

const PRS_EPOCH: f64 = 1948320.5;
const ISM_EPOCH: f64 = 1948439.5;

/// Python `a // b`.
fn fdiv(a: i64, b: i64) -> i64 {
    a.div_euclid(b) - i64::from(b < 0 && a.rem_euclid(b) != 0)
}

/// Python `a % b`.
fn fmod(a: i64, b: i64) -> i64 {
    a - b * fdiv(a, b)
}

/// Index into a 19-entry Gramps table with a Python index already in range.
fn idx(i: i64) -> usize {
    usize::try_from(i).expect("metonic year index is in 0..19")
}

fn tishri1(metonic_year: i64, molad_day: i64, molad_halakim: i64) -> i64 {
    let mut tishri1 = molad_day;
    let mut dow = fmod(tishri1, 7);
    let leap_year = [2, 5, 7, 10, 13, 16, 18].contains(&metonic_year);
    let last_was_leap_year = [3, 6, 8, 11, 14, 17, 0].contains(&metonic_year);

    // Apply rules 2, 3 and 4.
    if molad_halakim >= HBR_NOON
        || (!leap_year && dow == HBR_TUESDAY && molad_halakim >= HBR_AM3_11_20)
        || (last_was_leap_year && dow == HBR_MONDAY && molad_halakim >= HBR_AM9_32_43)
    {
        tishri1 += 1;
        dow += 1;
        if dow == 7 {
            dow = 0;
        }
    }
    // Apply rule 1 after the others because it can cause an additional delay of one day.
    if [HBR_WEDNESDAY, HBR_FRIDAY, HBR_SUNDAY].contains(&dow) {
        tishri1 += 1;
    }
    tishri1
}

/// Returns (metonic_cycle, metonic_year, molad_day, molad_halakim).
fn tishri_molad(input_day: i64) -> (i64, i64, i64, i64) {
    // Estimate the metonic cycle number; it may be an under estimate, never an over estimate.
    let mut metonic_cycle = fdiv(input_day + 310, 6940);
    let (mut molad_day, mut molad_halakim) = molad_of_metonic_cycle(metonic_cycle);

    while molad_day < (input_day - 6940 + 310) {
        metonic_cycle += 1;
        molad_halakim += HBR_HALAKIM_PER_METONIC_CYCLE;
        molad_day += fdiv(molad_halakim, HBR_HALAKIM_PER_DAY);
        molad_halakim = fmod(molad_halakim, HBR_HALAKIM_PER_DAY);
    }

    // Find the molad of Tishri closest to this date. As in Gramps, the loop variable keeps its last value when the loop ends without a break.
    let mut metonic_year = 0;
    for year in 0..20 {
        metonic_year = year;
        if molad_day > input_day - 74 {
            break;
        }
        molad_halakim += HBR_HALAKIM_PER_LUNAR_CYCLE * HBR_MONTHS_PER_YEAR[idx(year)];
        molad_day += fdiv(molad_halakim, HBR_HALAKIM_PER_DAY);
        molad_halakim = fmod(molad_halakim, HBR_HALAKIM_PER_DAY);
    }
    (metonic_cycle, metonic_year, molad_day, molad_halakim)
}

/// Returns (molad_day, molad_halakim).
fn molad_of_metonic_cycle(metonic_cycle: i64) -> (i64, i64) {
    // Start with the time of the first molad after creation.
    let mut r1 = HBR_NEW_MOON_OF_CREATION;

    // Calculate metonic_cycle * HALAKIM_PER_METONIC_CYCLE. The upper 32 bits of the result will be in r2 and the lower 16 bits will be in r1.
    r1 += metonic_cycle * (HBR_HALAKIM_PER_METONIC_CYCLE & 0xFFFF);
    let mut r2 = r1 >> 16;
    r2 += metonic_cycle * ((HBR_HALAKIM_PER_METONIC_CYCLE >> 16) & 0xFFFF);

    // Calculate r2r1 / HALAKIM_PER_DAY. The remainder will be in r1, the upper 16 bits of the quotient will be in d2 and the lower 16 bits will be in d1.
    let d2 = fdiv(r2, HBR_HALAKIM_PER_DAY);
    r2 -= d2 * HBR_HALAKIM_PER_DAY;
    r1 = (r2 << 16) | (r1 & 0xFFFF);
    let d1 = fdiv(r1, HBR_HALAKIM_PER_DAY);
    r1 -= d1 * HBR_HALAKIM_PER_DAY;

    ((d2 << 16) | d1, r1)
}

/// Returns (metonic_cycle, metonic_year, molad_day, molad_halakim, tishri1).
fn start_of_year(year: i64) -> (i64, i64, i64, i64, i64) {
    let metonic_cycle = fdiv(year - 1, 19);
    let metonic_year = fmod(year - 1, 19);
    let (mut molad_day, mut molad_halakim) = molad_of_metonic_cycle(metonic_cycle);

    molad_halakim += HBR_HALAKIM_PER_LUNAR_CYCLE * HBR_YEAR_OFFSET[idx(metonic_year)];
    molad_day += fdiv(molad_halakim, HBR_HALAKIM_PER_DAY);
    molad_halakim = fmod(molad_halakim, HBR_HALAKIM_PER_DAY);

    let ptishri1 = tishri1(metonic_year, molad_day, molad_halakim);
    (
        metonic_cycle,
        metonic_year,
        molad_day,
        molad_halakim,
        ptishri1,
    )
}

/// Convert a Jewish calendar date to an SDN number. Returns 0 for a month outside 1 to 13, as Gramps does.
pub fn hebrew_sdn(year: i64, month: i64, day: i64) -> i64 {
    let sdn = match month {
        // Tishri or Heshvan: no need for the year length.
        1 | 2 => {
            let (_, _, _, _, tishri1) = start_of_year(year);
            if month == 1 {
                tishri1 + day - 1
            } else {
                tishri1 + day + 29
            }
        }
        // Kislev: the year length is needed.
        3 => {
            let (_, metonic_year, mut molad_day, mut molad_halakim, tishri1_start) =
                start_of_year(year);
            // Find the end of the year.
            molad_halakim += HBR_HALAKIM_PER_LUNAR_CYCLE * HBR_MONTHS_PER_YEAR[idx(metonic_year)];
            molad_day += fdiv(molad_halakim, HBR_HALAKIM_PER_DAY);
            molad_halakim = fmod(molad_halakim, HBR_HALAKIM_PER_DAY);
            let tishri1_after = tishri1(fmod(metonic_year + 1, 19), molad_day, molad_halakim);
            let year_length = tishri1_after - tishri1_start;
            if year_length == 355 || year_length == 385 {
                tishri1_start + day + 59
            } else {
                tishri1_start + day + 58
            }
        }
        // Tevet, Shevat or Adar I: no need for the year length.
        4..=6 => {
            let (_, _, _, _, tishri1_after) = start_of_year(year + 1);
            let length_of_adar_1and2 = if HBR_MONTHS_PER_YEAR[idx(fmod(year - 1, 19))] == 12 {
                29
            } else {
                59
            };
            match month {
                4 => tishri1_after + day - length_of_adar_1and2 - 237,
                5 => tishri1_after + day - length_of_adar_1and2 - 208,
                _ => tishri1_after + day - length_of_adar_1and2 - 178,
            }
        }
        // Adar II or later: no need for the year length.
        _ => {
            let (_, _, _, _, tishri1_after) = start_of_year(year + 1);
            match month {
                7 => tishri1_after + day - 207,
                8 => tishri1_after + day - 178,
                9 => tishri1_after + day - 148,
                10 => tishri1_after + day - 119,
                11 => tishri1_after + day - 89,
                12 => tishri1_after + day - 60,
                13 => tishri1_after + day - 30,
                _ => return 0,
            }
        }
    };
    sdn + HBR_SDN_OFFSET
}

/// Convert an SDN number to a Hebrew calendar date.
pub fn hebrew_ymd(sdn: i64) -> Ymd {
    let input_day = sdn - HBR_SDN_OFFSET;
    // As in Gramps, an input_day <= 0 gives a date that is invalid in the Hebrew calendar.

    let (metonic_cycle, metonic_year, mut day1, mut halakim) = tishri_molad(input_day);
    let mut tishri1_start = tishri1(metonic_year, day1, halakim);
    let year;
    let tishri1_after;

    if input_day >= tishri1_start {
        // It found Tishri 1 at the start of the year.
        year = (metonic_cycle * 19) + metonic_year + 1;
        if input_day < tishri1_start + 59 {
            if input_day < tishri1_start + 30 {
                return (year, 1, input_day - tishri1_start + 1);
            }
            return (year, 2, input_day - tishri1_start - 29);
        }
        // The length of the year is needed, so find Tishri 1 of the next year.
        halakim += HBR_HALAKIM_PER_LUNAR_CYCLE * HBR_MONTHS_PER_YEAR[idx(metonic_year)];
        day1 += fdiv(halakim, HBR_HALAKIM_PER_DAY);
        halakim = fmod(halakim, HBR_HALAKIM_PER_DAY);
        tishri1_after = tishri1(fmod(metonic_year + 1, 19), day1, halakim);
    } else {
        // It found Tishri 1 at the end of the year.
        year = metonic_cycle * 19 + metonic_year;
        if input_day >= tishri1_start - 177 {
            // It is one of the last 6 months of the year.
            let (month, day) = if input_day > tishri1_start - 30 {
                (13, input_day - tishri1_start + 30)
            } else if input_day > tishri1_start - 60 {
                (12, input_day - tishri1_start + 60)
            } else if input_day > tishri1_start - 89 {
                (11, input_day - tishri1_start + 89)
            } else if input_day > tishri1_start - 119 {
                (10, input_day - tishri1_start + 119)
            } else if input_day > tishri1_start - 148 {
                (9, input_day - tishri1_start + 148)
            } else {
                (8, input_day - tishri1_start + 178)
            };
            return (year, month, day);
        }

        let mut month;
        let mut day;
        if HBR_MONTHS_PER_YEAR[idx(fmod(year - 1, 19))] == 13 {
            month = 7;
            day = input_day - tishri1_start + 207;
            if day > 0 {
                return (year, month, day);
            }
            month -= 1;
            day += 30;
            if day > 0 {
                return (year, month, day);
            }
            month -= 1;
            day += 30;
        } else {
            month = 6;
            day = input_day - tishri1_start + 207;
            if day > 0 {
                return (year, month, day);
            }
            month -= 1;
            day += 30;
        }

        if day > 0 {
            return (year, month, day);
        }
        month -= 1;
        day += 29;
        if day > 0 {
            return (year, month, day);
        }

        // The length of the year is needed, so find Tishri 1 of this year.
        tishri1_after = tishri1_start;
        let (_, metonic_year, day1, halakim) = tishri_molad(day1 - 365);
        tishri1_start = tishri1(metonic_year, day1, halakim);
    }

    let year_length = tishri1_after - tishri1_start;
    let mut day = input_day - tishri1_start - 29;
    if year_length == 355 || year_length == 385 {
        // Heshvan has 30 days.
        if day <= 30 {
            return (year, 2, day);
        }
        day -= 30;
    } else {
        // Heshvan has 29 days.
        if day <= 29 {
            return (year, 2, day);
        }
        day -= 29;
    }
    // It has to be Kislev.
    (year, 3, day)
}

/// Convert a Julian calendar date to an SDN number.
pub fn julian_sdn(year: i64, month: i64, day: i64) -> i64 {
    let mut year = if year < 0 { year + 4801 } else { year + 4800 };
    // Adjust the start of the year.
    let month = if month > 2 {
        month - 3
    } else {
        year -= 1;
        month + 9
    };
    fdiv(year * JLN_DAYS_PER_4_YEARS, 4) + fdiv(month * JLN_DAYS_PER_5_MONTHS + 2, 5) + day
        - JLN_SDN_OFFSET
}

/// Convert an SDN number to a Julian date.
pub fn julian_ymd(sdn: i64) -> Ymd {
    let temp = (sdn + JLN_SDN_OFFSET) * 4 - 1;

    // Calculate the year and day of year (1 <= day_of_year <= 366).
    let mut year = fdiv(temp, JLN_DAYS_PER_4_YEARS);
    let day_of_year = fdiv(fmod(temp, JLN_DAYS_PER_4_YEARS), 4) + 1;

    // Calculate the month and day of month.
    let temp = day_of_year * 5 - 3;
    let mut month = fdiv(temp, JLN_DAYS_PER_5_MONTHS);
    let day = fdiv(fmod(temp, JLN_DAYS_PER_5_MONTHS), 5) + 1;

    // Convert to the normal beginning of the year.
    if month < 10 {
        month += 3;
    } else {
        year += 1;
        month -= 9;
    }

    // Adjust to the B.C./A.D. type numbering.
    year -= 4800;
    if year <= 0 {
        year -= 1;
    }
    (year, month, day)
}

/// Convert a Gregorian date to an SDN number.
pub fn gregorian_sdn(year: i64, month: i64, day: i64) -> i64 {
    let mut year = if year < 0 { year + 4801 } else { year + 4800 };
    // Adjust the start of the year.
    let month = if month > 2 {
        month - 3
    } else {
        year -= 1;
        month + 9
    };
    fdiv(fdiv(year, 100) * GRG_DAYS_PER_400_YEARS, 4)
        + fdiv(fmod(year, 100) * GRG_DAYS_PER_4_YEARS, 4)
        + fdiv(month * GRG_DAYS_PER_5_MONTHS + 2, 5)
        + day
        - GRG_SDN_OFFSET
}

/// Convert an SDN number to a Gregorian date.
pub fn gregorian_ymd(sdn: i64) -> Ymd {
    let temp = (GRG_SDN_OFFSET + sdn) * 4 - 1;

    // Calculate the century (year/100).
    let century = fdiv(temp, GRG_DAYS_PER_400_YEARS);

    // Calculate the year and day of year (1 <= day_of_year <= 366).
    let temp = fdiv(fmod(temp, GRG_DAYS_PER_400_YEARS), 4) * 4 + 3;
    let mut year = (century * 100) + fdiv(temp, GRG_DAYS_PER_4_YEARS);
    let day_of_year = fdiv(fmod(temp, GRG_DAYS_PER_4_YEARS), 4) + 1;

    // Calculate the month and day of month.
    let temp = day_of_year * 5 - 3;
    let mut month = fdiv(temp, GRG_DAYS_PER_5_MONTHS);
    let day = fdiv(fmod(temp, GRG_DAYS_PER_5_MONTHS), 5) + 1;

    // Convert to the normal beginning of the year.
    if month < 10 {
        month += 3;
    } else {
        year += 1;
        month -= 9;
    }

    // Adjust to the B.C./A.D. type numbering.
    year -= 4800;
    if year <= 0 {
        year -= 1;
    }
    (year, month, day)
}

/// The `ValueError` Gramps raises for a French Republican date outside the period the calendar was in use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutsideRepublicanPeriod;

impl std::fmt::Display for OutsideRepublicanPeriod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Outside of the French Republican period")
    }
}

impl std::error::Error for OutsideRepublicanPeriod {}

fn check_republican_period(sdn: i64, restrict_period: bool) -> Result<(), OutsideRepublicanPeriod> {
    // The French Republican calendar was not in use before 22.9.1792 or after 1.1.1806.
    if restrict_period && !(2375840..=2380688).contains(&sdn) {
        return Err(OutsideRepublicanPeriod);
    }
    Ok(())
}

/// Convert a French Republican Calendar date to an SDN number.
pub fn french_sdn(
    year: i64,
    month: i64,
    day: i64,
    restrict_period: bool,
) -> Result<i64, OutsideRepublicanPeriod> {
    let sdn =
        fdiv(year * FR_DAYS_PER_4_YEARS, 4) + (month - 1) * FR_DAYS_PER_MONTH + day + FR_SDN_OFFSET;
    check_republican_period(sdn, restrict_period)?;
    Ok(sdn)
}

/// Convert an SDN number to a French Republican Calendar date.
pub fn french_ymd(sdn: i64, restrict_period: bool) -> Result<Ymd, OutsideRepublicanPeriod> {
    check_republican_period(sdn, restrict_period)?;
    let temp = (sdn - FR_SDN_OFFSET) * 4 - 1;
    let year = fdiv(temp, FR_DAYS_PER_4_YEARS);
    let day_of_year = fdiv(fmod(temp, FR_DAYS_PER_4_YEARS), 4);
    let month = fdiv(day_of_year, FR_DAYS_PER_MONTH) + 1;
    let day = fmod(day_of_year, FR_DAYS_PER_MONTH) + 1;
    Ok((year, month, day))
}

/// Convert a Persian date to an SDN number.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn persian_sdn(year: i64, month: i64, day: i64) -> i64 {
    let epbase = if year >= 0 { year - 474 } else { year - 473 };
    let epyear = 474 + fmod(epbase, 2820);

    let v1 = if month <= 7 {
        (month - 1) * 31
    } else {
        ((month - 1) * 30) + 6
    };
    let v2 = fdiv((epyear * 682) - 110, 2816);
    let v3 = (epyear - 1) * 365 + day;
    let v4 = fdiv(epbase, 2820) * 1029983;

    ((v1 + v2 + v3 + v4) as f64 + PRS_EPOCH - 1.0).ceil() as i64
}

/// Convert an SDN number to a Persian calendar date.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn persian_ymd(sdn: i64) -> Ymd {
    let depoch = sdn - 2121446;
    let cycle = (depoch as f64 / 1029983.0).floor() as i64;
    let cyear = fmod(depoch, 1029983);
    let ycycle = if cyear == 1029982 {
        2820
    } else {
        let aux1 = fdiv(cyear, 366);
        let aux2 = fmod(cyear, 366);
        fdiv((2134 * aux1) + (2816 * aux2) + 2815, 1028522) + aux1 + 1
    };

    let mut year = ycycle + (2820 * cycle) + 474;
    if year <= 0 {
        year -= 1;
    }

    let yday = sdn - persian_sdn(year, 1, 1) + 1;
    let month = if yday < 186 {
        (yday as f64 / 31.0).ceil() as i64
    } else {
        ((yday - 6) as f64 / 30.0).ceil() as i64
    };
    let day = (sdn - persian_sdn(year, month, 1)) + 1;
    (year, month, day)
}

/// Convert an Islamic date to an SDN number.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn islamic_sdn(year: i64, month: i64, day: i64) -> i64 {
    let v1 = (29.5 * (month - 1) as f64).ceil();
    let v2 = (year - 1) * 354;
    let v3 = fdiv(3 + (11 * year), 30);

    ((day + v2 + v3) as f64 + v1 + ISM_EPOCH - 1.0).ceil() as i64
}

/// Convert an SDN number to an Islamic calendar date.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
pub fn islamic_ymd(sdn: i64) -> Ymd {
    let sdn = sdn as f64 + 0.5;
    let year = (((30.0 * (sdn - ISM_EPOCH)) + 10646.0) / 10631.0).floor() as i64;
    let month =
        (((sdn - (29 + islamic_sdn(year, 1, 1)) as f64) / 29.5).ceil() + 1.0).min(12.0) as i64;
    // Python int() truncates toward zero, as `as i64` does.
    let day = ((sdn - islamic_sdn(year, month, 1) as f64) + 1.0) as i64;
    (year, month, day)
}

/// Convert a Swedish date to an SDN number.
pub fn swedish_sdn(year: i64, month: i64, day: i64) -> i64 {
    let datum = (year, month, day);
    // Swedish calendar.
    if ((1700, 3, 1)..=(1712, 2, 30)).contains(&datum) {
        return julian_sdn(year, month, day) - 1;
    }
    // Gregorian calendar (1753-03-01).
    if (1753, 3, 1) <= datum {
        return gregorian_sdn(year, month, day);
    }
    julian_sdn(year, month, day)
}

/// Convert an SDN number to a Swedish calendar date.
pub fn swedish_ymd(sdn: i64) -> Ymd {
    if sdn == 2346425 {
        return (1712, 2, 30);
    }
    // Swedish calendar.
    if (2342042..2346425).contains(&sdn) {
        return julian_ymd(sdn + 1);
    }
    // Gregorian calendar (1753-03-01).
    if sdn >= 2361390 {
        return gregorian_ymd(sdn);
    }
    julian_ymd(sdn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_floor_division() {
        assert_eq!((fdiv(7, 2), fmod(7, 2)), (3, 1));
        assert_eq!((fdiv(-7, 2), fmod(-7, 2)), (-4, 1));
        assert_eq!((fdiv(7, -2), fmod(7, -2)), (-4, -1));
        assert_eq!((fdiv(-7, -2), fmod(-7, -2)), (3, -1));
    }

    #[test]
    fn french_republican_period() {
        // Expected values from gramps/gen/lib/gcalendar.py.
        assert_eq!(french_ymd(2375840, true), Ok((1, 1, 1)));
        assert_eq!(french_ymd(2375839, true), Err(OutsideRepublicanPeriod));
        assert_eq!(french_ymd(2380689, true), Err(OutsideRepublicanPeriod));
        assert_eq!(french_sdn(1, 1, 1, true), Ok(2375840));
        assert_eq!(french_sdn(30, 1, 1, true), Err(OutsideRepublicanPeriod));
        assert_eq!(french_sdn(30, 1, 1, false), Ok(2386432));
    }

    #[test]
    fn hebrew_invalid_month() {
        assert_eq!(hebrew_sdn(5780, 14, 1), 0);
    }
}
