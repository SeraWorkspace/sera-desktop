use crate::store::{
    date::{civil_from_days, days_from_civil},
    Column, Dictionary,
};

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 3_600_000.0;
const DAY: f64 = 86_400_000.0;
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const PERIODS: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Calendar<'a> {
    pub grain: &'a str,
    pub fiscal: u32,
    pub zero: bool,
}

impl Default for Calendar<'_> {
    fn default() -> Self {
        Self {
            grain: "",
            fiscal: 1,
            zero: false,
        }
    }
}

pub type Floor = fn(f64, u32) -> f64;
pub type Name = fn(f64, u32) -> String;

pub struct Grain(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub Floor,
    pub Floor,
    pub Name,
);

inventory::collect!(Grain);

impl Grain {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn all() -> Vec<&'static Grain> {
        let mut all: Vec<_> = inventory::iter::<Grain>.into_iter().collect();
        all.sort_by_key(|g| g.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Grain> {
        inventory::iter::<Grain>.into_iter().find(|g| g.id() == id)
    }

    pub fn floor(&self, moment: f64, fiscal: u32) -> f64 {
        (self.3)(moment, fiscal)
    }

    pub fn next(&self, key: f64, fiscal: u32) -> f64 {
        (self.4)(key, fiscal)
    }

    pub fn label(&self, key: f64, fiscal: u32) -> String {
        (self.5)(key, fiscal)
    }
}

#[derive(Clone, Copy)]
pub struct Periods(pub &'static Grain, pub u32, pub bool);

impl Periods {
    pub fn of(calendar: &Calendar<'_>, column: &Column) -> Option<Self> {
        column.precision()?;
        Grain::find(calendar.grain)
            .map(|grain| Self(grain, calendar.fiscal.clamp(1, 12), calendar.zero))
    }

    pub fn key(&self, moment: f64) -> f64 {
        self.0.floor(moment, self.1)
    }

    pub fn label(&self, key: f64) -> String {
        self.0.label(key, self.1)
    }

    pub fn keys(&self, moments: &[f64]) -> Vec<f64> {
        moments.iter().map(|m| self.key(*m)).collect()
    }

    pub fn span(&self, first: f64, last: f64) -> Vec<f64> {
        std::iter::successors(Some(first), |key| Some(self.0.next(*key, self.1)))
            .take_while(|key| *key <= last)
            .take(PERIODS)
            .collect()
    }

    pub fn fill(&self, points: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            return points;
        };
        if !self.2 {
            return points;
        }
        let mut given = points.iter().peekable();
        self.span(first.0, last.0)
            .into_iter()
            .map(|key| match given.next_if(|p| p.0 == key) {
                Some(point) => *point,
                None => (key, 0.0),
            })
            .collect()
    }

    pub fn present(&self, column: &Column) -> Vec<f64> {
        let moments = column.ordinals().unwrap_or_default();
        let validity = column.validity();
        let mut present: Vec<f64> = (0..moments.len())
            .filter(|r| validity.get(*r))
            .map(|r| self.key(moments[r]))
            .collect();
        present.sort_by(f64::total_cmp);
        present.dedup();
        if self.2 {
            if let (Some(first), Some(last)) = (present.first(), present.last()) {
                present = self.span(*first, *last);
            }
        }
        present
    }

    pub fn column(&self, column: &Column) -> Option<Column> {
        let moments = column.ordinals()?;
        let validity = column.validity();
        let keys = self.keys(moments);
        let present = self.present(column);
        let mut dictionary = Dictionary::default();
        present.iter().for_each(|key| {
            dictionary.intern(&self.label(*key));
        });
        let codes = keys
            .iter()
            .enumerate()
            .map(|(r, key)| match validity.get(r) {
                true => present.partition_point(|k| k < key) as u32,
                false => 0,
            })
            .collect();
        Some(Column::Text(codes, dictionary, validity.clone()))
    }
}

fn days(moment: f64) -> i64 {
    (moment / DAY).floor() as i64
}

fn at(days: i64) -> f64 {
    days as f64 * DAY
}

fn civil(moment: f64) -> (i64, u32, u32) {
    civil_from_days(days(moment))
}

fn first_of(year: i64, month: u32) -> f64 {
    at(days_from_civil(year, month, 1))
}

fn months_later(key: f64, months: i64) -> f64 {
    let (year, month, _) = civil(key);
    let index = year * 12 + month as i64 - 1 + months;
    first_of(index.div_euclid(12), (index.rem_euclid(12) + 1) as u32)
}

fn every(moment: f64, unit: f64) -> f64 {
    (moment / unit).floor() * unit
}

fn weekday(moment: f64) -> i64 {
    (days(moment) + 3).rem_euclid(7)
}

fn monday(moment: f64, _: u32) -> f64 {
    at(days(moment) - weekday(moment))
}

fn iso_week(key: f64) -> (i64, i64) {
    let thursday = days(key) + 3;
    let (year, _, _) = civil_from_days(thursday);
    (year, (thursday - days_from_civil(year, 1, 1)) / 7 + 1)
}

fn month(moment: f64, _: u32) -> f64 {
    let (year, month, _) = civil(moment);
    first_of(year, month)
}

fn quarter(moment: f64, _: u32) -> f64 {
    let (year, month, _) = civil(moment);
    first_of(year, (month - 1) / 3 * 3 + 1)
}

fn year(moment: f64, _: u32) -> f64 {
    first_of(civil(moment).0, 1)
}

fn fiscal(moment: f64, start: u32) -> f64 {
    let (year, month, _) = civil(moment);
    match month >= start {
        true => first_of(year, start),
        false => first_of(year - 1, start),
    }
}

fn clock(key: f64, _: u32) -> String {
    let (year, month, day) = civil(key);
    let within = key - at(days(key));
    let (hour, minute) = (
        (within / HOUR).floor() as i64,
        ((within % HOUR) / MINUTE).floor() as i64,
    );
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}")
}

fn day_name(key: f64, _: u32) -> String {
    let (year, month, day) = civil(key);
    format!("{year:04}-{month:02}-{day:02}")
}

fn week_name(key: f64, _: u32) -> String {
    let (year, week) = iso_week(key);
    format!("{year:04}-W{week:02}")
}

fn month_name(key: f64, _: u32) -> String {
    let (year, month, _) = civil(key);
    format!("{year:04}-{month:02}")
}

fn quarter_name(key: f64, _: u32) -> String {
    let (year, month, _) = civil(key);
    format!("Q{} {year:04}", (month - 1) / 3 + 1)
}

fn year_name(key: f64, _: u32) -> String {
    format!("{:04}", civil(key).0)
}

fn fiscal_name(key: f64, start: u32) -> String {
    let year = civil(key).0;
    match start {
        1 => format!("FY{year}"),
        _ => format!("FY{}", year + 1),
    }
}

inventory::submit! { Grain("minute", "Minute", 0, |m, _| every(m, MINUTE), |k, _| k + MINUTE, clock) }
inventory::submit! { Grain("hour", "Hour", 1, |m, _| every(m, HOUR), |k, _| k + HOUR, clock) }
inventory::submit! { Grain("day", "Day", 2, |m, _| every(m, DAY), |k, _| k + DAY, day_name) }
inventory::submit! { Grain("week", "Week (ISO)", 3, monday, |k, _| k + 7.0 * DAY, week_name) }
inventory::submit! { Grain("month", "Month", 4, month, |k, _| months_later(k, 1), month_name) }
inventory::submit! { Grain("quarter", "Quarter", 5, quarter, |k, _| months_later(k, 3), quarter_name) }
inventory::submit! { Grain("year", "Year", 6, year, |k, _| months_later(k, 12), year_name) }
inventory::submit! { Grain("fiscal", "Fiscal year", 7, fiscal, |k, _| months_later(k, 12), fiscal_name) }
inventory::submit! { Grain("weekday", "Day of week", 8, |m, _| weekday(m) as f64, |k, _| k + 1.0, |k, _| WEEKDAYS[k as usize % 7].into()) }
inventory::submit! { Grain("month_of_year", "Month of year", 9, |m, _| (civil(m).1 - 1) as f64, |k, _| k + 1.0, |k, _| MONTHS[k as usize % 12].into()) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::date;

    fn moment(text: &str) -> f64 {
        date::FORMATS[0].parse(text).unwrap().0
    }

    fn named(grain: &str, text: &str, fiscal: u32) -> String {
        let grain = Grain::find(grain).unwrap();
        grain.label(grain.floor(moment(text), fiscal), fiscal)
    }

    #[test]
    fn grains_are_unique_and_ordered() {
        let ids: Vec<_> = Grain::all().iter().map(|g| g.id()).collect();
        assert_eq!(
            ids,
            [
                "minute",
                "hour",
                "day",
                "week",
                "month",
                "quarter",
                "year",
                "fiscal",
                "weekday",
                "month_of_year"
            ]
        );
    }

    #[test]
    fn labels_calendar_periods() {
        assert_eq!(named("month", "2025-03-31", 1), "2025-03");
        assert_eq!(named("quarter", "2025-05-02", 1), "Q2 2025");
        assert_eq!(named("year", "2024-12-31", 1), "2024");
        assert_eq!(named("day", "2025-03-31T23:59", 1), "2025-03-31");
        assert_eq!(named("hour", "2025-03-31T23:59:10", 1), "2025-03-31 23:00");
        assert_eq!(
            named("minute", "2025-03-31T23:59:10", 1),
            "2025-03-31 23:59"
        );
        assert_eq!(named("weekday", "2025-03-31", 1), "Mon");
        assert_eq!(named("month_of_year", "2025-03-31", 1), "Mar");
    }

    #[test]
    fn iso_weeks_cross_years() {
        assert_eq!(named("week", "2025-04-02", 1), "2025-W14");
        assert_eq!(named("week", "2024-12-30", 1), "2025-W01");
        assert_eq!(named("week", "2021-01-03", 1), "2020-W53");
        assert_eq!(named("week", "2026-01-01", 1), "2026-W01");
    }

    #[test]
    fn fiscal_years_start_on_their_month() {
        assert_eq!(named("fiscal", "2025-03-31", 1), "FY2025");
        assert_eq!(named("fiscal", "2025-03-31", 4), "FY2025");
        assert_eq!(named("fiscal", "2025-04-01", 4), "FY2026");
        assert_eq!(named("fiscal", "2024-12-31", 7), "FY2025");
    }

    #[test]
    fn spans_and_fills_missing_periods() {
        let periods = Periods(Grain::find("month").unwrap(), 1, true);
        let (jan, apr) = (moment("2025-01-01"), moment("2025-04-01"));
        assert_eq!(periods.span(jan, apr).len(), 4);
        let filled = periods.fill(vec![(jan, 1.0), (apr, 4.0)]);
        assert_eq!(
            filled.iter().map(|p| p.1).collect::<Vec<_>>(),
            [1.0, 0.0, 0.0, 4.0]
        );
        let skipped = Periods(Grain::find("month").unwrap(), 1, false);
        assert_eq!(skipped.fill(vec![(jan, 1.0), (apr, 4.0)]).len(), 2);
    }
}
