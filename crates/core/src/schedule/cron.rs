use std::fmt;

use crate::store::date::{civil_from_days, days_from_civil};

const MINUTE: i64 = 60_000;
const DAY: i64 = 1_440;
const HORIZON: i64 = 366 * 8;
const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Field(&'static str, u32, u32);

const FIELDS: [Field; 5] = [
    Field("minute", 0, 59),
    Field("hour", 0, 23),
    Field("day of month", 1, 31),
    Field("month", 1, 12),
    Field("day of week", 0, 7),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Set {
    bits: u64,
    every: bool,
}

impl Set {
    fn has(&self, value: u32) -> bool {
        self.bits & (1 << value) != 0
    }

    fn values(&self, field: Field) -> impl Iterator<Item = u32> + '_ {
        (field.1..=field.2).filter(|value| self.has(*value))
    }

    fn count(&self) -> u32 {
        self.bits.count_ones()
    }
}

fn number(text: &str, field: Field) -> Result<u32, String> {
    let value: u32 = text
        .parse()
        .map_err(|_| format!("{text} is not a number in the {} field", field.0))?;

    match (field.1..=field.2).contains(&value) {
        true => Ok(value),
        false => Err(format!(
            "{value} is outside {}–{} in the {} field",
            field.1, field.2, field.0
        )),
    }
}

fn span(text: &str, field: Field) -> Result<(u32, u32), String> {
    match text {
        "*" => Ok((field.1, field.2)),
        _ => match text.split_once('-') {
            Some((low, high)) => {
                let (low, high) = (number(low, field)?, number(high, field)?);

                match low <= high {
                    true => Ok((low, high)),
                    false => Err(format!("{text} runs backwards in the {} field", field.0)),
                }
            }
            None => number(text, field).map(|value| (value, value)),
        },
    }
}

fn part(text: &str, field: Field) -> Result<u64, String> {
    let (range, step) = match text.split_once('/') {
        Some((range, step)) => (range, number(step, Field(field.0, 1, field.2.max(1)))?),
        None => (text, 1),
    };

    let (low, high) = span(range, field)?;
    let high = match range.contains('-') || range == "*" || step == 1 {
        true => high,
        false => field.2,
    };

    Ok((low..=high)
        .step_by(step as usize)
        .fold(0, |bits, value| bits | 1 << value))
}

fn set(text: &str, field: Field) -> Result<Set, String> {
    let bits = text
        .split(',')
        .map(|item| part(item, field))
        .try_fold(0, |bits, part| part.map(|part| bits | part))?;

    Ok(Set {
        bits,
        every: text == "*",
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cron {
    text: String,
    minutes: Set,
    hours: Set,
    days: Set,
    months: Set,
    weekdays: Set,
}

impl Cron {
    pub fn parse(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text.split_whitespace().collect();

        if parts.len() != FIELDS.len() {
            return Err(format!(
                "a schedule has five fields (minute hour day month weekday), this one has {}",
                parts.len()
            ));
        }

        let sets = parts
            .iter()
            .zip(FIELDS)
            .map(|(text, field)| set(text, field))
            .collect::<Result<Vec<_>, _>>()?;

        let mut weekdays = sets[4];

        if weekdays.has(7) {
            weekdays.bits = (weekdays.bits | 1) & !(1 << 7);
        }

        Ok(Self {
            text: parts.join(" "),
            minutes: sets[0],
            hours: sets[1],
            days: sets[2],
            months: sets[3],
            weekdays,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn on(&self, day: i64) -> bool {
        let (_, month, date) = civil_from_days(day);
        let weekday = (day + 4).rem_euclid(7) as u32;

        let by_date = self.days.has(date);
        let by_weekday = self.weekdays.has(weekday);

        let matches = match (self.days.every, self.weekdays.every) {
            (true, true) => true,
            (false, true) => by_date,
            (true, false) => by_weekday,
            (false, false) => by_date || by_weekday,
        };

        self.months.has(month) && matches
    }

    fn within(&self, day: i64, from: u32) -> Option<u32> {
        if !self.on(day) {
            return None;
        }

        self.hours.values(FIELDS[1]).find_map(|hour| {
            self.minutes
                .values(FIELDS[0])
                .map(|minute| hour * 60 + minute)
                .find(|time| *time >= from)
        })
    }

    pub fn next(&self, after: i64, offset: i32) -> Option<i64> {
        let local = after.div_euclid(MINUTE) + offset as i64 + 1;
        let (first, start) = (local.div_euclid(DAY), local.rem_euclid(DAY) as u32);

        (first..first + HORIZON).find_map(|day| {
            let from = if day == first { start } else { 0 };

            self.within(day, from)
                .map(|time| (day * DAY + time as i64 - offset as i64) * MINUTE)
        })
    }

    pub fn upcoming(&self, after: i64, offset: i32, count: usize) -> Vec<i64> {
        std::iter::successors(self.next(after, offset), |last| self.next(*last, offset))
            .take(count)
            .collect()
    }

    fn clock(&self) -> Option<String> {
        let one = |set: &Set, field| (set.count() == 1).then(|| set.values(field).next());

        let hour = one(&self.hours, FIELDS[1]).flatten()?;
        let minute = one(&self.minutes, FIELDS[0]).flatten()?;

        Some(format!("{hour:02}:{minute:02}"))
    }

    fn weekdays(&self) -> String {
        let named: Vec<&str> = self
            .weekdays
            .values(Field("", 0, 6))
            .map(|day| WEEKDAYS[day as usize])
            .collect();

        match named.as_slice() {
            ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"] => "weekday".to_owned(),
            _ => named.join(", "),
        }
    }

    pub fn describe(&self) -> String {
        let every = |set: &Set| set.every;
        let calendar = every(&self.days) && every(&self.months);

        match self.clock() {
            Some(at) if calendar && every(&self.weekdays) => format!("Every day at {at}"),
            Some(at) if calendar => format!("Every {} at {at}", self.weekdays()),
            Some(at) if every(&self.months) && every(&self.weekdays) && self.days.count() == 1 => {
                let date = self.days.values(FIELDS[2]).next().unwrap_or(1);

                format!("Every month on day {date} at {at}")
            }
            None if calendar && every(&self.weekdays) && every(&self.hours) => {
                match self.minutes.count() {
                    1 => format!(
                        "Every hour at :{:02}",
                        self.minutes.values(FIELDS[0]).next().unwrap_or(0)
                    ),
                    _ => format!("At minutes {} of every hour", self.list(&self.minutes)),
                }
            }
            _ => format!("On the schedule {}", self.text),
        }
    }

    fn list(&self, set: &Set) -> String {
        set.values(FIELDS[0])
            .map(|value| value.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl fmt::Display for Cron {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

pub fn at(year: i64, month: u32, day: u32, hour: u32, minute: u32) -> i64 {
    (days_from_civil(year, month, day) * DAY + (hour * 60 + minute) as i64) * MINUTE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn next(text: &str, after: i64) -> i64 {
        Cron::parse(text).unwrap().next(after, 0).unwrap()
    }

    #[test]
    fn finds_the_next_minute_that_matches() {
        let noon = at(2026, 12, 25, 12, 0);

        assert_eq!(next("* * * * *", noon), at(2026, 12, 25, 12, 1));
        assert_eq!(next("30 7 * * *", noon), at(2026, 12, 26, 7, 30));
        assert_eq!(next("*/15 * * * *", noon), at(2026, 12, 25, 12, 15));
        assert_eq!(next("0 9 1 * *", noon), at(2027, 1, 1, 9, 0));
        assert_eq!(next("0 0 29 2 *", noon), at(2028, 2, 29, 0, 0));
    }

    #[test]
    fn reads_weekdays_ranges_lists_and_sunday_as_seven() {
        let friday = at(2026, 12, 25, 18, 0);

        assert_eq!(next("0 8 * * 1-5", friday), at(2026, 12, 28, 8, 0));
        assert_eq!(next("0 8 * * 7", friday), at(2026, 12, 27, 8, 0));
        assert_eq!(next("0 8 * * 0", friday), at(2026, 12, 27, 8, 0));
        assert_eq!(next("5,40 * * * *", friday), at(2026, 12, 25, 18, 5));
        assert_eq!(next("0 8 13 * 5", friday), at(2027, 1, 1, 8, 0));
    }

    #[test]
    fn honours_the_local_offset() {
        let parsed = Cron::parse("0 7 * * *").unwrap();
        let utc = at(2026, 12, 25, 0, 0);

        assert_eq!(parsed.next(utc, 60), Some(at(2026, 12, 25, 6, 0)));
        assert_eq!(parsed.next(utc, -300), Some(at(2026, 12, 25, 12, 0)));
    }

    #[test]
    fn lists_upcoming_runs_in_order() {
        let runs = Cron::parse("0 */6 * * *")
            .unwrap()
            .upcoming(at(2026, 12, 25, 1, 0), 0, 3);

        assert_eq!(
            runs,
            [
                at(2026, 12, 25, 6, 0),
                at(2026, 12, 25, 12, 0),
                at(2026, 12, 25, 18, 0)
            ]
        );
    }

    #[test]
    fn explains_bad_schedules() {
        assert!(Cron::parse("* * *").unwrap_err().contains("five fields"));
        assert!(Cron::parse("61 * * * *").unwrap_err().contains("minute"));
        assert!(Cron::parse("0 5-2 * * *")
            .unwrap_err()
            .contains("backwards"));
        assert!(Cron::parse("x * * * *")
            .unwrap_err()
            .contains("not a number"));
        assert_eq!(Cron::parse("0 0 31 2 *").unwrap().next(0, 0), None);
    }

    #[test]
    fn describes_common_schedules_in_words() {
        let words = |text| Cron::parse(text).unwrap().describe();

        assert_eq!(words("30 7 * * *"), "Every day at 07:30");
        assert_eq!(words("0 8 * * 1-5"), "Every weekday at 08:00");
        assert_eq!(words("0 9 * * 1"), "Every Monday at 09:00");
        assert_eq!(words("15 6 1 * *"), "Every month on day 1 at 06:15");
        assert_eq!(words("5 * * * *"), "Every hour at :05");
        assert_eq!(words("0 9 1 1 *"), "On the schedule 0 9 1 1 *");
    }
}
