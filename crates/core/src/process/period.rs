use std::time::{SystemTime, UNIX_EPOCH};

use crate::store::date::{civil_from_days, days_from_civil};

const DAY: f64 = 86_400_000.0;

pub type Span = fn(i64, i64) -> (i64, i64);

pub struct Period(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub bool,
    pub Span,
);

inventory::collect!(Period);

impl Period {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn counted(&self) -> bool {
        self.3
    }

    pub fn all() -> Vec<&'static Period> {
        let mut all: Vec<_> = inventory::iter::<Period>.into_iter().collect();
        all.sort_by_key(|p| p.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Period> {
        inventory::iter::<Period>.into_iter().find(|p| p.id() == id)
    }

    pub fn span(&self, today: i64, count: i64) -> (i64, i64) {
        (self.4)(today, count.max(1))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window(pub f64, pub f64);

impl Window {
    pub fn parse(raw: &str, today: i64) -> Option<Self> {
        let mut words = raw.split_whitespace();
        let period = Period::find(words.next()?)?;
        let count = words.next().and_then(|n| n.parse().ok()).unwrap_or(1);
        let (first, after) = period.span(today, count);
        Some(Self(first as f64 * DAY, after as f64 * DAY))
    }

    pub fn holds(&self, moment: f64) -> bool {
        moment >= self.0 && moment < self.1
    }

    pub fn describe(raw: &str, today: i64) -> Option<String> {
        let mut words = raw.split_whitespace();
        let period = Period::find(words.next()?)?;
        let count: i64 = words.next().and_then(|n| n.parse().ok()).unwrap_or(1);
        let (first, after) = period.span(today, count);
        let day = |days: i64| {
            let (y, m, d) = civil_from_days(days);
            format!("{y:04}-{m:02}-{d:02}")
        };
        let title = match (period.counted(), count) {
            (true, 1) => period
                .title()
                .replace("N ", "1 ")
                .trim_end_matches('s')
                .to_owned(),
            (true, _) => period.title().replace("N ", &format!("{count} ")),
            (false, _) => period.title().to_owned(),
        };
        Some(format!("{title}, {} to {}", day(first), day(after - 1)))
    }
}

pub fn today() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| (d.as_millis() as f64 / DAY).floor() as i64)
}

fn month_start(days: i64, shift: i64) -> i64 {
    let (year, month, _) = civil_from_days(days);
    let index = year * 12 + month as i64 - 1 + shift;
    days_from_civil(index.div_euclid(12), (index.rem_euclid(12) + 1) as u32, 1)
}

fn months_back(days: i64, months: i64) -> i64 {
    let (year, month, day) = civil_from_days(days);
    let index = year * 12 + month as i64 - 1 - months;
    let (y, m) = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
    let last = month_start(days_from_civil(y, m, 1), 1) - days_from_civil(y, m, 1);
    days_from_civil(y, m, day.min(last as u32))
}

fn monday(days: i64) -> i64 {
    days - (days + 3).rem_euclid(7)
}

fn quarter(days: i64) -> i64 {
    let (_, month, _) = civil_from_days(days);
    month_start(days, -((month as i64 - 1) % 3))
}

fn year(days: i64) -> i64 {
    days_from_civil(civil_from_days(days).0, 1, 1)
}

inventory::submit! { Period("last_days", "last N days", 0, true, |t, n| (t - n + 1, t + 1)) }
inventory::submit! { Period("last_weeks", "last N weeks", 1, true, |t, n| (t - 7 * n + 1, t + 1)) }
inventory::submit! { Period("last_months", "last N months", 2, true, |t, n| (months_back(t, n) + 1, t + 1)) }
inventory::submit! { Period("this_week", "this week", 3, false, |t, _| (monday(t), monday(t) + 7)) }
inventory::submit! { Period("previous_week", "previous week", 4, false, |t, _| (monday(t) - 7, monday(t))) }
inventory::submit! { Period("this_month", "this month", 5, false, |t, _| (month_start(t, 0), month_start(t, 1))) }
inventory::submit! { Period("previous_month", "previous month", 6, false, |t, _| (month_start(t, -1), month_start(t, 0))) }
inventory::submit! { Period("this_quarter", "this quarter", 7, false, |t, _| (quarter(t), month_start(quarter(t), 3))) }
inventory::submit! { Period("previous_quarter", "previous quarter", 8, false, |t, _| (month_start(quarter(t), -3), quarter(t))) }
inventory::submit! { Period("this_year", "this year", 9, false, |t, _| (year(t), month_start(year(t), 12))) }
inventory::submit! { Period("previous_year", "previous year", 10, false, |t, _| (month_start(year(t), -12), year(t))) }
inventory::submit! { Period("year_to_date", "year to date", 11, false, |t, _| (year(t), t + 1)) }
inventory::submit! { Period("month_to_date", "month to date", 12, false, |t, _| (month_start(t, 0), t + 1)) }

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i64, m: u32, d: u32) -> i64 {
        days_from_civil(y, m, d)
    }

    fn told(raw: &str) -> String {
        Window::describe(raw, day(2026, 12, 23)).unwrap()
    }

    #[test]
    fn resolves_each_period_relative_to_today() {
        assert_eq!(told("last_days 7"), "last 7 days, 2026-12-17 to 2026-12-23");
        assert_eq!(
            told("last_weeks 2"),
            "last 2 weeks, 2026-12-10 to 2026-12-23"
        );
        assert_eq!(
            told("last_months 3"),
            "last 3 months, 2026-09-24 to 2026-12-23"
        );
        assert_eq!(told("this_week"), "this week, 2026-12-21 to 2026-12-27");
        assert_eq!(
            told("previous_week"),
            "previous week, 2026-12-14 to 2026-12-20"
        );
        assert_eq!(told("this_month"), "this month, 2026-12-01 to 2026-12-31");
        assert_eq!(
            told("previous_month"),
            "previous month, 2026-11-01 to 2026-11-30"
        );
        assert_eq!(
            told("this_quarter"),
            "this quarter, 2026-10-01 to 2026-12-31"
        );
        assert_eq!(
            told("previous_quarter"),
            "previous quarter, 2026-07-01 to 2026-09-30"
        );
        assert_eq!(told("this_year"), "this year, 2026-01-01 to 2026-12-31");
        assert_eq!(
            told("previous_year"),
            "previous year, 2025-01-01 to 2025-12-31"
        );
        assert_eq!(
            told("year_to_date"),
            "year to date, 2026-01-01 to 2026-12-23"
        );
        assert_eq!(
            told("month_to_date"),
            "month to date, 2026-12-01 to 2026-12-23"
        );
    }

    #[test]
    fn clamps_month_ends_and_crosses_years() {
        let march = day(2025, 3, 31);
        assert_eq!(
            Window::describe("last_months 1", march).unwrap(),
            "last 1 month, 2025-03-01 to 2025-03-31"
        );
        assert_eq!(
            Window::describe("previous_quarter", day(2025, 2, 10)).unwrap(),
            "previous quarter, 2024-10-01 to 2024-12-31"
        );
        assert_eq!(
            Window::describe("previous_month", day(2025, 1, 5)).unwrap(),
            "previous month, 2024-12-01 to 2024-12-31"
        );
    }

    #[test]
    fn holds_the_moments_of_its_days_only() {
        let window = Window::parse("last_days 2", day(2025, 1, 10)).unwrap();
        assert!(window.holds(day(2025, 1, 9) as f64 * DAY));
        assert!(window.holds(day(2025, 1, 10) as f64 * DAY + 86_399_999.0));
        assert!(!window.holds(day(2025, 1, 11) as f64 * DAY));
        assert!(!window.holds(day(2025, 1, 8) as f64 * DAY + 86_399_999.0));
        assert!(Window::parse("someday", 0).is_none());
        assert_eq!(Period::all().len(), 13);
    }
}
