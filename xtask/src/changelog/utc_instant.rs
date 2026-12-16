//! This module owns the UTC instants and calendar dates the changelog reads:
//! GitHub's `YYYY-MM-DDTHH:MM:SSZ` timestamps and release `YYYY-MM-DD` dates.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

const SECONDS_PER_DAY: u64 = 86_400;

/// A calendar date in the proleptic Gregorian calendar, years 1970 to 9999.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct ReleaseDate {
    year: u16,
    month: u8,
    day: u8,
}

/// A whole-second UTC instant in GitHub's canonical timestamp spelling.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct UtcInstant {
    date: ReleaseDate,
    hour: u8,
    minute: u8,
    second: u8,
}

impl ReleaseDate {
    /// Admits exactly `YYYY-MM-DD` naming a real date.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let bytes = text.as_bytes();
        let [y0, y1, y2, y3, b'-', m0, m1, b'-', d0, d1] = *bytes else {
            return None;
        };
        let year = u16::try_from(decimal(&[y0, y1, y2, y3])?).ok()?;
        let month = u8::try_from(decimal(&[m0, m1])?).ok()?;
        let day = u8::try_from(decimal(&[d0, d1])?).ok()?;
        Self::new(year, month, day)
    }

    fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid = (1970..=9999).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        valid.then_some(Self { year, month, day })
    }

    /// Returns the UTC date of the host clock; the only clock read in the
    /// changelog, used when `release` is given no `--date`.
    pub(super) fn today() -> Option<Self> {
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
        Self::from_days_since_epoch(seconds.checked_div(SECONDS_PER_DAY)?)
    }

    fn from_days_since_epoch(mut days: u64) -> Option<Self> {
        let mut year: u16 = 1970;
        while days >= days_in_year(year) {
            days = days.checked_sub(days_in_year(year))?;
            year = year.checked_add(1)?;
        }
        let mut month: u8 = 1;
        while days >= u64::from(days_in_month(year, month)) {
            days = days.checked_sub(u64::from(days_in_month(year, month)))?;
            month = month.checked_add(1)?;
        }
        let day = u8::try_from(days.checked_add(1)?).ok()?;
        Self::new(year, month, day)
    }
}

impl UtcInstant {
    /// Admits exactly `YYYY-MM-DDTHH:MM:SSZ` naming a real instant; leap
    /// seconds and every other spelling are refused.
    pub(super) fn parse(text: &str) -> Option<Self> {
        let (date, time) = text.split_once('T')?;
        let date = ReleaseDate::parse(date)?;
        let [h0, h1, b':', i0, i1, b':', s0, s1, b'Z'] = *time.as_bytes() else {
            return None;
        };
        let hour = u8::try_from(decimal(&[h0, h1])?).ok()?;
        let minute = u8::try_from(decimal(&[i0, i1])?).ok()?;
        let second = u8::try_from(decimal(&[s0, s1])?).ok()?;
        let valid = hour < 24 && minute < 60 && second < 60;
        valid.then_some(Self {
            date,
            hour,
            minute,
            second,
        })
    }
}

impl fmt::Display for ReleaseDate {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

impl fmt::Display for UtcInstant {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{}T{:02}:{:02}:{:02}Z",
            self.date, self.hour, self.minute, self.second
        )
    }
}

fn decimal(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |value, digit| {
        let digit = char::from(*digit).to_digit(10)?;
        value.checked_mul(10)?.checked_add(digit)
    })
}

const fn is_leap(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

const fn days_in_year(year: u16) -> u64 {
    if is_leap(year) { 366 } else { 365 }
}

const fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
#[path = "utc_instant_tests.rs"]
mod tests;
