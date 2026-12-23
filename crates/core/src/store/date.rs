use std::fmt::Write;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Precision {
    Month,
    Day,
    Minute,
    Second,
    Milli,
}

impl Precision {
    pub const METADATA: &'static str = "sera.precision";

    pub fn label(self) -> &'static str {
        match self {
            Precision::Month => "month",
            Precision::Day => "day",
            Precision::Minute => "minute",
            Precision::Second => "second",
            Precision::Milli => "milli",
        }
    }

    pub fn from_label(label: &str) -> Option<Precision> {
        [
            Precision::Month,
            Precision::Day,
            Precision::Minute,
            Precision::Second,
            Precision::Milli,
        ]
        .into_iter()
        .find(|precision| precision.label() == label)
    }
}

const DAY: i64 = 86_400_000;

#[derive(Default)]
struct Clock {
    hour: u32,
    minute: u32,
    second: u32,
    milli: u32,
    offset: i64,
}

pub type Parse = fn(&str) -> Option<(f64, Precision)>;

pub struct DateFormat(pub &'static str, pub Parse);

impl DateFormat {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn parse(&self, text: &str) -> Option<(f64, Precision)> {
        (self.1)(text.trim())
    }
}

pub const FORMATS: [DateFormat; 3] = [
    DateFormat("iso", iso_moment),
    DateFormat("day-month-year", day_month_year),
    DateFormat("month-day-year", month_day_year),
];

fn number(text: &str, min: usize, max: usize) -> Option<u32> {
    (text.len() >= min && text.len() <= max && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub fn days_in(year: i64, month: u32) -> u32 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

fn offset(zone: &str) -> Option<i64> {
    let (sign, rest) = match zone.as_bytes().first()? {
        b'+' => (1, &zone[1..]),
        b'-' => (-1, &zone[1..]),
        _ => return None,
    };
    let rest = rest.replace(':', "");
    let (hours, minutes) = (
        number(rest.get(..2)?, 2, 2)?,
        number(rest.get(2..)?, 0, 2).unwrap_or(0),
    );
    (hours < 24 && minutes < 60).then_some(sign * (hours as i64 * 60 + minutes as i64))
}

fn clock(text: &str) -> Option<(Clock, Precision)> {
    let (text, offset) = match text.strip_suffix(['Z', 'z']) {
        Some(rest) => (rest, 0),
        None => match text.rfind(['+', '-']).filter(|at| *at >= 4) {
            Some(at) => (&text[..at], offset(&text[at..])?),
            None => (text, 0),
        },
    };
    let mut parts = text.split(':');
    let (hour, minute) = (number(parts.next()?, 1, 2)?, number(parts.next()?, 2, 2)?);
    let (second, milli, precision) = match parts.next() {
        None => (0, 0, Precision::Minute),
        Some(seconds) => match seconds.split_once(['.', ',']) {
            None => (number(seconds, 2, 2)?, 0, Precision::Second),
            Some((whole, fraction)) => {
                let digits = number(fraction, 1, 9)?;
                let milli =
                    (digits as f64 / 10f64.powi(fraction.len() as i32) * 1000.0).round() as u32;
                (number(whole, 2, 2)?, milli.min(999), Precision::Milli)
            }
        },
    };
    (parts.next().is_none() && hour < 24 && minute < 60 && second < 61).then_some((
        Clock {
            hour,
            minute,
            second,
            milli,
            offset,
        },
        precision,
    ))
}

fn moment(year: i64, month: u32, day: u32, time: Option<&str>) -> Option<(f64, Precision)> {
    if !(1..=12).contains(&month) || day == 0 || day > days_in(year, month) {
        return None;
    }
    let (clock, precision) = match time.map(str::trim).filter(|t| !t.is_empty()) {
        Some(time) => clock(time)?,
        None => (Clock::default(), Precision::Day),
    };
    let ms = days_from_civil(year, month, day) * DAY
        + (clock.hour as i64 * 3_600 + clock.minute as i64 * 60 + clock.second as i64) * 1000
        + clock.milli as i64
        - clock.offset * 60_000;
    Some((ms as f64, precision))
}

fn split(text: &str) -> (&str, Option<&str>) {
    match text.find(['T', 't', ' ']) {
        Some(at) => (&text[..at], Some(&text[at + 1..])),
        None => (text, None),
    }
}

fn iso_moment(text: &str) -> Option<(f64, Precision)> {
    let (date, time) = split(text);
    let mut parts = date.split(['-', '/']);
    let year = number(parts.next()?, 4, 4)? as i64;
    let month = number(parts.next()?, 1, 2)?;
    match parts.next() {
        None if time.is_none() => {
            moment(year, month, 1, None).map(|(ms, _)| (ms, Precision::Month))
        }
        None => None,
        Some(day) => match parts.next() {
            None => moment(year, month, number(day, 1, 2)?, time),
            Some(_) => None,
        },
    }
}

fn numeric_date(text: &str) -> Option<(u32, u32, i64, Option<&str>)> {
    let (date, time) = split(text);
    let mut parts = date.split(['/', '.', '-']);
    let (first, second) = (number(parts.next()?, 1, 2)?, number(parts.next()?, 1, 2)?);
    let year = number(parts.next()?, 4, 4)? as i64;
    parts
        .next()
        .is_none()
        .then_some((first, second, year, time))
}

fn day_month_year(text: &str) -> Option<(f64, Precision)> {
    let (day, month, year, time) = numeric_date(text)?;
    moment(year, month, day, time)
}

fn month_day_year(text: &str) -> Option<(f64, Precision)> {
    let (month, day, year, time) = numeric_date(text)?;
    moment(year, month, day, time)
}

pub fn iso(text: &str) -> Option<(f64, Precision)> {
    FORMATS[0].parse(text)
}

pub fn detect<'a>(values: impl Iterator<Item = &'a str> + Clone) -> Option<&'static DateFormat> {
    let mut present = values.filter(|v| !v.trim().is_empty()).peekable();
    present.peek()?;
    FORMATS
        .iter()
        .find(|format| present.clone().all(|value| format.parse(value).is_some()))
}

pub fn best<'a>(values: impl Iterator<Item = &'a str> + Clone) -> &'static DateFormat {
    detect(values.clone()).unwrap_or_else(|| {
        FORMATS
            .iter()
            .max_by_key(|format| values.clone().filter(|v| format.parse(v).is_some()).count())
            .expect("there is at least one date format")
    })
}

pub fn format(ms: f64, precision: Precision) -> String {
    let ms = ms as i64;
    let (days, rest) = (ms.div_euclid(DAY), ms.rem_euclid(DAY));
    let (year, month, day) = civil_from_days(days);
    let mut text = match precision {
        Precision::Month => format!("{year:04}-{month:02}"),
        _ => format!("{year:04}-{month:02}-{day:02}"),
    };
    let (hour, minute, second, milli) = (
        rest / 3_600_000,
        rest / 60_000 % 60,
        rest / 1000 % 60,
        rest % 1000,
    );
    let _ = match precision {
        Precision::Month | Precision::Day => Ok(()),
        Precision::Minute => write!(text, " {hour:02}:{minute:02}"),
        Precision::Second => write!(text, " {hour:02}:{minute:02}:{second:02}"),
        Precision::Milli => write!(text, " {hour:02}:{minute:02}:{second:02}.{milli:03}"),
    };
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Option<String> {
        FORMATS
            .iter()
            .find_map(|f| f.parse(text))
            .map(|(ms, precision)| format(ms, precision))
    }

    #[test]
    fn reads_iso_dates_times_and_zones() {
        assert_eq!(read("2025-01"), Some("2025-01".into()));
        assert_eq!(read("2024-02-29"), Some("2024-02-29".into()));
        assert_eq!(read("2024/3/7"), Some("2024-03-07".into()));
        assert_eq!(read("2024-03-07T09:05"), Some("2024-03-07 09:05".into()));
        assert_eq!(
            read("2024-03-07 09:05:30"),
            Some("2024-03-07 09:05:30".into())
        );
        assert_eq!(
            read("2024-03-07T09:05:30.25Z"),
            Some("2024-03-07 09:05:30.250".into())
        );
        assert_eq!(
            read("2024-03-07T01:00:00+02:00"),
            Some("2024-03-06 23:00:00".into())
        );
        assert_eq!(
            read("1969-12-31T23:59:59Z"),
            Some("1969-12-31 23:59:59".into())
        );
    }

    #[test]
    fn rejects_impossible_dates_and_plain_numbers() {
        assert!(read("2023-02-29").is_none());
        assert!(read("2024-13-01").is_none());
        assert!(read("2024-01-01T25:00").is_none());
        assert!(read("12").is_none());
        assert!(read("1/2").is_none());
        assert!(read("north").is_none());
    }

    #[test]
    fn day_first_unless_the_values_prove_otherwise() {
        let european = ["03/04/2024", "25/12/2024"];
        assert_eq!(
            detect(european.iter().copied()).map(DateFormat::id),
            Some("day-month-year")
        );
        let american = ["03/04/2024", "12/25/2024"];
        assert_eq!(
            detect(american.iter().copied()).map(DateFormat::id),
            Some("month-day-year")
        );
        assert!(detect(["2024-01-01", "soon"].iter().copied()).is_none());
        assert!(detect(["", " "].iter().copied()).is_none());
        assert_eq!(
            best(["2024-01-01", "soon", "2024-02-01"].iter().copied()).id(),
            "iso"
        );
    }

    #[test]
    fn civil_days_round_trip() {
        for days in [-800_000, -1, 0, 1, 19_000, 2_932_896] {
            let (y, m, d) = civil_from_days(days);
            assert_eq!(days_from_civil(y, m, d), days);
        }
    }
}
