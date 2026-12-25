use std::cmp::Ordering;

use crate::store::date::{civil_from_days, days_from_civil, days_in};

use super::{Periods, ShapeError};

const DAY: f64 = 86_400_000.0;
const CYCLIC: [&str; 2] = ["weekday", "month_of_year"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Quick<'a> {
    pub id: &'a str,
    pub span: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Each,
    Window,
    Year,
}

impl Reach {
    pub fn label(self) -> &'static str {
        match self {
            Reach::Each => "each",
            Reach::Window => "window",
            Reach::Year => "year",
        }
    }
}

pub struct Frame<'a> {
    pub values: &'a [Option<f64>],
    pub span: usize,
    pub year: &'a [Option<usize>],
}

pub type Compute = fn(&Frame<'_>) -> Vec<Option<f64>>;

pub struct Calculation(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub Reach,
    pub Compute,
);

inventory::collect!(Calculation);

impl Calculation {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn reach(&self) -> Reach {
        self.3
    }

    pub fn all() -> Vec<&'static Calculation> {
        let mut all: Vec<_> = inventory::iter::<Calculation>.into_iter().collect();
        all.sort_by_key(|c| c.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Calculation> {
        inventory::iter::<Calculation>
            .into_iter()
            .find(|c| c.id() == id)
    }

    pub fn compute(&self, frame: &Frame<'_>) -> Vec<Option<f64>> {
        (self.4)(frame)
    }

    pub fn over(
        &self,
        keys: &[f64],
        values: &[Option<f64>],
        periods: Option<Periods>,
        span: usize,
        dated: bool,
    ) -> Result<Vec<Option<f64>>, ShapeError> {
        let cyclic = periods.is_some_and(|p| CYCLIC.contains(&p.0.id()));
        if self.reach() == Reach::Year && (!dated || cyclic) {
            return Err(ShapeError(format!("{} needs a date axis", self.title())));
        }
        let dense = match (periods, keys.first(), keys.last()) {
            (Some(periods), Some(first), Some(last)) => periods.span(*first, *last),
            _ => keys.to_vec(),
        };
        let at: Vec<usize> = keys
            .iter()
            .map(|key| dense.partition_point(|k| k < key))
            .collect();
        let width = dense.len();
        let mut laid = vec![None; width];
        at.iter()
            .zip(values)
            .filter(|(i, _)| **i < width)
            .for_each(|(i, value)| laid[*i] = *value);
        let year = match self.reach() {
            Reach::Year => years(&dense, periods),
            _ => Vec::new(),
        };
        let computed = self.compute(&Frame {
            values: &laid,
            span: span.max(1),
            year: &year,
        });
        Ok(at
            .iter()
            .map(|i| computed.get(*i).copied().flatten())
            .collect())
    }

    pub fn points(
        &self,
        points: Vec<(f64, f64)>,
        periods: Option<Periods>,
        span: usize,
        dated: bool,
    ) -> Result<Vec<(f64, f64)>, ShapeError> {
        let keys: Vec<f64> = points.iter().map(|p| p.0).collect();
        let values: Vec<Option<f64>> = points.iter().map(|p| Some(p.1)).collect();
        let computed = self.over(&keys, &values, periods, span, dated)?;
        Ok(keys
            .into_iter()
            .zip(computed)
            .filter_map(|(key, value)| value.map(|v| (key, v)))
            .collect())
    }

    pub fn grid(
        &self,
        keys: &[f64],
        series: Vec<Vec<f64>>,
        periods: Option<Periods>,
        span: usize,
        dated: bool,
    ) -> Result<(Vec<usize>, Vec<Vec<f64>>), ShapeError> {
        let computed = series
            .iter()
            .map(|values| self.over(keys, &present(values), periods, span, dated))
            .collect::<Result<Vec<_>, _>>()?;
        let kept: Vec<usize> = (0..keys.len())
            .filter(|i| computed.iter().any(|values| values[*i].is_some()))
            .collect();
        Ok((
            kept.clone(),
            computed
                .iter()
                .map(|values| absent(&kept.iter().map(|i| values[*i]).collect::<Vec<_>>()))
                .collect(),
        ))
    }
}

pub fn present(values: &[f64]) -> Vec<Option<f64>> {
    values.iter().map(|v| (!v.is_nan()).then_some(*v)).collect()
}

pub fn absent(values: &[Option<f64>]) -> Vec<f64> {
    values.iter().map(|v| v.unwrap_or(f64::NAN)).collect()
}

pub fn year_before(moment: f64) -> f64 {
    let days = (moment / DAY).floor() as i64;
    let within = moment - days as f64 * DAY;
    let (year, month, day) = civil_from_days(days);
    let day = day.min(days_in(year - 1, month));
    days_from_civil(year - 1, month, day) as f64 * DAY + within
}

fn year_after(moment: f64) -> f64 {
    let days = (moment / DAY).floor() as i64;
    let within = moment - days as f64 * DAY;
    let (year, month, day) = civil_from_days(days);
    let day = day.min(days_in(year + 1, month));
    days_from_civil(year + 1, month, day) as f64 * DAY + within
}

pub fn prior(moment: f64, periods: Option<Periods>) -> Option<f64> {
    match periods {
        Some(periods) => Some(periods.key(year_before(moment))),
        None => {
            let before = year_before(moment);
            (year_after(before) == moment).then_some(before)
        }
    }
}

pub fn years(keys: &[f64], periods: Option<Periods>) -> Vec<Option<usize>> {
    keys.iter()
        .map(|key| {
            let before = prior(*key, periods).filter(|_| key.is_finite())?;
            keys.binary_search_by(|k| k.total_cmp(&before)).ok()
        })
        .collect()
}

fn running_total(frame: &Frame<'_>) -> Vec<Option<f64>> {
    frame
        .values
        .iter()
        .scan(0.0, |sum, value| {
            Some(value.map(|v| {
                *sum += v;
                *sum
            }))
        })
        .collect()
}

fn previous(frame: &Frame<'_>, combine: fn(f64, f64) -> Option<f64>) -> Vec<Option<f64>> {
    let values = frame.values;
    (0..values.len())
        .map(
            |i| match (i.checked_sub(1).and_then(|p| values[p]), values[i]) {
                (Some(before), Some(now)) => combine(now, before),
                _ => None,
            },
        )
        .collect()
}

fn earlier(frame: &Frame<'_>, combine: fn(f64, f64) -> Option<f64>) -> Vec<Option<f64>> {
    frame
        .values
        .iter()
        .zip(frame.year)
        .map(
            |(now, before)| match (*now, before.and_then(|b| frame.values[b])) {
                (Some(now), Some(before)) => combine(now, before),
                _ => None,
            },
        )
        .collect()
}

fn difference(now: f64, before: f64) -> Option<f64> {
    Some(now - before)
}

fn change(now: f64, before: f64) -> Option<f64> {
    (before != 0.0).then_some(now / before - 1.0)
}

fn then(_: f64, before: f64) -> Option<f64> {
    Some(before)
}

fn rolling(frame: &Frame<'_>, mean: bool) -> Vec<Option<f64>> {
    let (values, span) = (frame.values, frame.span);
    let (mut sum, mut missing) = (0.0, 0usize);
    (0..values.len())
        .map(|i| {
            match values[i] {
                Some(v) => sum += v,
                None => missing += 1,
            }
            if i >= span {
                match values[i - span] {
                    Some(v) => sum -= v,
                    None => missing -= 1,
                }
            }
            (i + 1 >= span && missing == 0).then_some(match mean {
                true => sum / span as f64,
                false => sum,
            })
        })
        .collect()
}

fn ranked(values: &[Option<f64>]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..values.len()).filter(|i| values[*i].is_some()).collect();
    order.sort_by(|a, b| {
        values[*b]
            .partial_cmp(&values[*a])
            .unwrap_or(Ordering::Equal)
            .then(a.cmp(b))
    });
    order
}

fn rank(frame: &Frame<'_>) -> Vec<Option<f64>> {
    let values = frame.values;
    let order = ranked(values);
    let mut ranks = vec![None; values.len()];
    let mut place = 0.0;
    order.iter().enumerate().for_each(|(i, row)| {
        if i == 0 || values[order[i - 1]] != values[*row] {
            place = (i + 1) as f64;
        }
        ranks[*row] = Some(place);
    });
    ranks
}

fn total(values: &[Option<f64>]) -> f64 {
    values.iter().flatten().sum()
}

fn share(frame: &Frame<'_>) -> Vec<Option<f64>> {
    let total = total(frame.values);
    frame
        .values
        .iter()
        .map(|v| v.filter(|_| total != 0.0).map(|v| v / total))
        .collect()
}

fn pareto(frame: &Frame<'_>) -> Vec<Option<f64>> {
    let values = frame.values;
    let total = total(values);
    let mut shares = vec![None; values.len()];
    let mut sum = 0.0;
    ranked(values).into_iter().for_each(|row| {
        sum += values[row].unwrap_or(0.0);
        shares[row] = (total != 0.0).then_some(sum / total);
    });
    shares
}

inventory::submit! { Calculation("running_total", "Running total", 0, Reach::Each, running_total) }
inventory::submit! { Calculation("difference", "Difference from previous", 1, Reach::Each, |f| previous(f, difference)) }
inventory::submit! { Calculation("change", "% change from previous", 2, Reach::Each, |f| previous(f, change)) }
inventory::submit! { Calculation("last_year", "Same period last year", 3, Reach::Year, |f| earlier(f, then)) }
inventory::submit! { Calculation("yoy", "% change from last year", 4, Reach::Year, |f| earlier(f, change)) }
inventory::submit! { Calculation("rolling_mean", "Rolling mean", 5, Reach::Window, |f| rolling(f, true)) }
inventory::submit! { Calculation("rolling_sum", "Rolling sum", 6, Reach::Window, |f| rolling(f, false)) }
inventory::submit! { Calculation("rank", "Rank", 7, Reach::Each, rank) }
inventory::submit! { Calculation("share", "Percent of total", 8, Reach::Each, share) }
inventory::submit! { Calculation("pareto", "Cumulative share (Pareto)", 9, Reach::Each, pareto) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shape::Grain;
    use crate::store::date;

    fn moment(text: &str) -> f64 {
        date::FORMATS[0].parse(text).unwrap().0
    }

    fn plain(id: &str, values: &[Option<f64>], span: usize) -> Vec<Option<f64>> {
        Calculation::find(id).unwrap().compute(&Frame {
            values,
            span,
            year: &[],
        })
    }

    fn near(got: &[Option<f64>], want: &[Option<f64>]) {
        assert_eq!(got.len(), want.len(), "{got:?}");
        got.iter().zip(want).for_each(|(g, w)| match (g, w) {
            (Some(g), Some(w)) => assert!((g - w).abs() < 1e-9, "{got:?} != {want:?}"),
            _ => assert_eq!(g, w, "{got:?} != {want:?}"),
        });
    }

    const SALES: [Option<f64>; 6] = [
        Some(10.0),
        Some(12.0),
        None,
        Some(9.0),
        Some(15.0),
        Some(12.0),
    ];

    #[test]
    fn calculations_are_unique_and_ordered() {
        let ids: Vec<_> = Calculation::all().iter().map(|c| c.id()).collect();
        assert_eq!(ids.len(), 10);
        assert_eq!(ids[0], "running_total");
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
    }

    #[test]
    fn matches_pandas_cumsum_diff_and_pct_change() {
        near(
            &plain("running_total", &SALES, 1),
            &[
                Some(10.0),
                Some(22.0),
                None,
                Some(31.0),
                Some(46.0),
                Some(58.0),
            ],
        );
        near(
            &plain("difference", &SALES, 1),
            &[None, Some(2.0), None, None, Some(6.0), Some(-3.0)],
        );
        near(
            &plain("change", &SALES, 1),
            &[
                None,
                Some(0.2),
                None,
                None,
                Some(15.0 / 9.0 - 1.0),
                Some(-0.2),
            ],
        );
    }

    #[test]
    fn matches_pandas_rolling_with_full_windows() {
        let values: Vec<Option<f64>> = [1.0, 2.0, 3.0, 4.0, 5.0].map(Some).to_vec();
        near(
            &plain("rolling_mean", &values, 3),
            &[None, None, Some(2.0), Some(3.0), Some(4.0)],
        );
        near(
            &plain("rolling_sum", &SALES, 2),
            &[None, Some(22.0), None, None, Some(24.0), Some(27.0)],
        );
    }

    #[test]
    fn matches_pandas_rank_share_and_pareto() {
        near(
            &plain("rank", &SALES, 1),
            &[Some(4.0), Some(2.0), None, Some(5.0), Some(1.0), Some(2.0)],
        );
        near(
            &plain("share", &SALES, 1),
            &[
                Some(10.0 / 58.0),
                Some(12.0 / 58.0),
                None,
                Some(9.0 / 58.0),
                Some(15.0 / 58.0),
                Some(12.0 / 58.0),
            ],
        );
        near(
            &plain("pareto", &SALES, 1),
            &[
                Some(49.0 / 58.0),
                Some(27.0 / 58.0),
                None,
                Some(1.0),
                Some(15.0 / 58.0),
                Some(39.0 / 58.0),
            ],
        );
    }

    #[test]
    fn previous_period_follows_the_calendar_across_gaps() {
        let periods = Periods(Grain::find("month").unwrap(), 1, false);
        let keys = [
            moment("2025-01-01"),
            moment("2025-02-01"),
            moment("2025-04-01"),
        ];
        let values = [Some(10.0), Some(20.0), Some(40.0)];
        let change = Calculation::find("change").unwrap();
        near(
            &change.over(&keys, &values, Some(periods), 1, true).unwrap(),
            &[None, Some(1.0), None],
        );
        near(
            &change.over(&keys, &values, None, 1, true).unwrap(),
            &[None, Some(1.0), Some(1.0)],
        );
    }

    #[test]
    fn same_period_last_year_at_every_grain() {
        let month = Periods(Grain::find("month").unwrap(), 1, false);
        let keys: Vec<f64> = (0..24)
            .map(|i| moment(&format!("{}-{:02}-01", 2023 + i / 12, i % 12 + 1)))
            .collect();
        let values: Vec<Option<f64>> = (0..24).map(|i| Some(100.0 + i as f64)).collect();
        let yoy = Calculation::find("yoy")
            .unwrap()
            .over(&keys, &values, Some(month), 1, true)
            .unwrap();
        assert!(yoy[..12].iter().all(Option::is_none));
        near(&yoy[12..13], &[Some(112.0 / 100.0 - 1.0)]);
        let week = Periods(Grain::find("week").unwrap(), 1, false);
        let monday = moment("2025-04-07");
        let before = prior(monday, Some(week)).unwrap();
        assert_eq!(date::format(before, date::Precision::Day), "2024-04-01");
        assert_eq!(prior(moment("2024-02-29"), None), None);
        assert_eq!(
            prior(moment("2024-02-28"), None),
            Some(moment("2023-02-28"))
        );
        let cyclic = Periods(Grain::find("weekday").unwrap(), 1, false);
        assert!(Calculation::find("yoy")
            .unwrap()
            .over(&[0.0], &[Some(1.0)], Some(cyclic), 1, true)
            .is_err());
        assert!(Calculation::find("last_year")
            .unwrap()
            .over(&[0.0], &[Some(1.0)], None, 1, false)
            .is_err());
    }
}
