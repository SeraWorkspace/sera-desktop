use super::{
    code::{Arg, Code, Language, Render},
    function::{argument, Doc, Function, Returns},
    value::{finite, Type, Value, DAY},
};
use crate::store::date::{civil_from_days, days_from_civil, days_in};

const HOUR: f64 = 3_600_000.0;

fn days(ms: f64) -> i64 {
    (ms / DAY).floor() as i64
}

fn civil(ms: f64) -> (i64, u32, u32) {
    civil_from_days(days(ms))
}

fn weekday(ms: f64) -> u32 {
    ((days(ms).rem_euclid(7) + 3) % 7 + 1) as u32
}

fn iso_week(ms: f64) -> u32 {
    let thursday = days(ms) - i64::from(weekday(ms)) + 4;
    let (year, _, _) = civil_from_days(thursday);
    ((thursday - days_from_civil(year, 1, 1)) / 7 + 1) as u32
}

fn part<'a>(args: &[Value<'a>], pick: fn(f64) -> f64) -> Value<'a> {
    finite(argument(args, 0).date().map(pick))
}

fn year<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| civil(ms).0 as f64)
}

fn month<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| f64::from(civil(ms).1))
}

fn day<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| f64::from(civil(ms).2))
}

fn quarter<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| f64::from((civil(ms).1 - 1) / 3 + 1))
}

fn week<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| f64::from(iso_week(ms)))
}

fn day_of_week<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| f64::from(weekday(ms)))
}

fn hour<'a>(args: &[Value<'a>]) -> Value<'a> {
    part(args, |ms| (ms.rem_euclid(DAY) / HOUR).floor())
}

pub fn made(year: f64, month: f64, day: f64) -> Option<f64> {
    let (year, month, day) = (
        year.round() as i64,
        month.round() as i64,
        day.round() as i64,
    );
    let month = u32::try_from(month).ok().filter(|m| (1..=12).contains(m))?;
    let day = u32::try_from(day)
        .ok()
        .filter(|d| *d >= 1 && *d <= days_in(year, month))?;
    Some(days_from_civil(year, month, day) as f64 * DAY)
}

fn date<'a>(args: &[Value<'a>]) -> Value<'a> {
    let numbers: Option<Vec<f64>> = args.iter().map(Value::number).collect();
    numbers
        .and_then(|n| made(n[0], n[1], n[2]))
        .map_or(Value::Null, Value::Date)
}

fn today<'a>(_: &[Value<'a>]) -> Value<'a> {
    Value::Date(crate::process::today() as f64 * DAY)
}

fn unit<'a>(args: &[Value<'a>], at: usize, fallback: &str) -> Option<String> {
    match args.get(at) {
        None => Some(fallback.to_owned()),
        Some(value) => value
            .text()
            .map(|text| text.trim().trim_end_matches('s').to_ascii_lowercase()),
    }
}

fn months(ms: f64) -> i64 {
    let (year, month, _) = civil(ms);
    year * 12 + i64::from(month) - 1
}

fn date_diff<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(start), Some(end), Some(unit)) = (
        argument(args, 0).date(),
        argument(args, 1).date(),
        unit(args, 2, "day"),
    ) else {
        return Value::Null;
    };
    let difference = match unit.as_str() {
        "day" => (days(end) - days(start)) as f64,
        "week" => ((days(end) - days(start)) / 7) as f64,
        "hour" => ((end - start) / HOUR).trunc(),
        "month" => (months(end) - months(start)) as f64,
        "quarter" => (months(end).div_euclid(3) - months(start).div_euclid(3)) as f64,
        "year" => (civil(end).0 - civil(start).0) as f64,
        _ => return Value::Null,
    };
    Value::Number(difference)
}

fn add_days<'a>(args: &[Value<'a>]) -> Value<'a> {
    match (argument(args, 0).date(), argument(args, 1).number()) {
        (Some(ms), Some(n)) => Value::Date(ms + n.round() * DAY),
        _ => Value::Null,
    }
}

pub fn shifted(ms: f64, count: i64) -> f64 {
    let (year, month, day) = civil(ms);
    let index = year * 12 + i64::from(month) - 1 + count;
    let (year, month) = (index.div_euclid(12), (index.rem_euclid(12) + 1) as u32);
    let day = day.min(days_in(year, month));
    days_from_civil(year, month, day) as f64 * DAY + ms.rem_euclid(DAY)
}

fn add_months<'a>(args: &[Value<'a>]) -> Value<'a> {
    match (argument(args, 0).date(), argument(args, 1).number()) {
        (Some(ms), Some(n)) => Value::Date(shifted(ms, n.round() as i64)),
        _ => Value::Null,
    }
}

fn trunc_date<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(ms), Some(unit)) = (argument(args, 0).date(), unit(args, 1, "month")) else {
        return Value::Null;
    };
    let (year, month, _) = civil(ms);
    let start = match unit.as_str() {
        "day" => days(ms),
        "week" => days(ms) - i64::from(weekday(ms)) + 1,
        "month" => days_from_civil(year, month, 1),
        "quarter" => days_from_civil(year, (month - 1) / 3 * 3 + 1, 1),
        "year" => days_from_civil(year, 1, 1),
        _ => return Value::Null,
    };
    Value::Date(start as f64 * DAY)
}

fn unit_of(arg: Option<&Arg>, fallback: &str) -> String {
    arg.and_then(Arg::raw)
        .unwrap_or(fallback)
        .trim()
        .trim_end_matches('s')
        .to_ascii_lowercase()
}

fn differenced(language: Language, args: &[Arg]) -> String {
    let (start, end) = (&args[0].code, &args[1].code);
    let unit = unit_of(args.get(2), "day");
    match (language, unit.as_str()) {
        (Language::Pandas, "week") => format!("(({end} - {start}).dt.days // 7)"),
        (Language::Pandas, "hour") => format!("(({end} - {start}).dt.total_seconds() // 3600)"),
        (Language::Pandas, "month") => format!("(({end}.dt.year - {start}.dt.year) * 12 + {end}.dt.month - {start}.dt.month)"),
        (Language::Pandas, "quarter") => format!("(({end}.dt.year - {start}.dt.year) * 4 + {end}.dt.quarter - {start}.dt.quarter)"),
        (Language::Pandas, "year") => format!("({end}.dt.year - {start}.dt.year)"),
        (Language::Pandas, _) => format!("({end} - {start}).dt.days"),
        (Language::Polars, "week") => format!("(({end} - {start}).dt.total_days() // 7)"),
        (Language::Polars, "hour") => format!("({end} - {start}).dt.total_hours()"),
        (Language::Polars, "month") => format!("(({end}.dt.year() - {start}.dt.year()) * 12 + {end}.dt.month() - {start}.dt.month())"),
        (Language::Polars, "quarter") => format!("(({end}.dt.year() - {start}.dt.year()) * 4 + {end}.dt.quarter() - {start}.dt.quarter())"),
        (Language::Polars, "year") => format!("({end}.dt.year() - {start}.dt.year())"),
        (Language::Polars, _) => format!("({end} - {start}).dt.total_days()"),
        (Language::Sql, unit) => format!("DATE_DIFF('{unit}', {start}, {end})"),
    }
}

fn months_added(language: Language, args: &[Arg]) -> String {
    let (moment, count) = (&args[0].code, &args[1].code);
    match language {
        Language::Pandas => format!("({moment} + pd.DateOffset(months={count}))"),
        Language::Polars => match args[1].amount() {
            Some(n) => format!("{moment}.dt.offset_by(\"{}mo\")", n.round() as i64),
            None => format!("{moment}.dt.offset_by({count}.cast(pl.Utf8) + \"mo\")"),
        },
        Language::Sql => format!("({moment} + INTERVAL ({count}) MONTH)"),
    }
}

fn truncated(language: Language, args: &[Arg]) -> String {
    let moment = &args[0].code;
    let unit = unit_of(args.get(1), "month");
    let frequency = match unit.as_str() {
        "week" => ("W-SUN", "1w"),
        "quarter" => ("Q", "1q"),
        "year" => ("Y", "1y"),
        "day" => ("D", "1d"),
        _ => ("M", "1mo"),
    };
    match language {
        Language::Pandas => format!("{moment}.dt.to_period(\"{}\").dt.start_time", frequency.0),
        Language::Polars => format!("{moment}.dt.truncate(\"{}\")", frequency.1),
        Language::Sql => format!("DATE_TRUNC('{unit}', {moment})"),
    }
}

inventory::submit! { Function("year", "Dates", Doc("year(date)", "The year of the date.", "year(order_date)"), (1, 1), Returns::Is(Type::Number), year, Code(Render::Template("{0}.dt.year"), Render::Template("{0}.dt.year()"), Render::Template("EXTRACT(YEAR FROM {0})"))) }
inventory::submit! { Function("month", "Dates", Doc("month(date)", "The month of the date, 1 to 12.", "month(order_date)"), (1, 1), Returns::Is(Type::Number), month, Code(Render::Template("{0}.dt.month"), Render::Template("{0}.dt.month()"), Render::Template("EXTRACT(MONTH FROM {0})"))) }
inventory::submit! { Function("day", "Dates", Doc("day(date)", "The day of the month, 1 to 31.", "day(order_date)"), (1, 1), Returns::Is(Type::Number), day, Code(Render::Template("{0}.dt.day"), Render::Template("{0}.dt.day()"), Render::Template("EXTRACT(DAY FROM {0})"))) }
inventory::submit! { Function("quarter", "Dates", Doc("quarter(date)", "The quarter of the year, 1 to 4.", "\"Q\" & quarter(order_date)"), (1, 1), Returns::Is(Type::Number), quarter, Code(Render::Template("{0}.dt.quarter"), Render::Template("{0}.dt.quarter()"), Render::Template("EXTRACT(QUARTER FROM {0})"))) }
inventory::submit! { Function("week", "Dates", Doc("week(date)", "The ISO week number, 1 to 53, weeks starting on Monday.", "week(order_date)"), (1, 1), Returns::Is(Type::Number), week, Code(Render::Template("{0}.dt.isocalendar().week"), Render::Template("{0}.dt.week()"), Render::Template("EXTRACT(WEEK FROM {0})"))) }
inventory::submit! { Function("weekday", "Dates", Doc("weekday(date)", "The day of the week, 1 for Monday to 7 for Sunday.", "if(weekday(day) >= 6, \"weekend\", \"weekday\")"), (1, 1), Returns::Is(Type::Number), day_of_week, Code(Render::Template("({0}.dt.dayofweek + 1)"), Render::Template("{0}.dt.weekday()"), Render::Template("EXTRACT(ISODOW FROM {0})"))) }
inventory::submit! { Function("hour", "Dates", Doc("hour(date)", "The hour of the day, 0 to 23.", "hour(created_at)"), (1, 1), Returns::Is(Type::Number), hour, Code(Render::Template("{0}.dt.hour"), Render::Template("{0}.dt.hour()"), Render::Template("EXTRACT(HOUR FROM {0})"))) }
inventory::submit! { Function("date", "Dates", Doc("date(year, month, day)", "The date made of its parts, empty when it does not exist.", "date(year(order_date), 12, 31)"), (3, 3), Returns::Is(Type::Date), date, Code(Render::Template("pd.to_datetime(pd.DataFrame({\"year\": {0}, \"month\": {1}, \"day\": {2}}))"), Render::Template("pl.date({0}, {1}, {2})"), Render::Template("MAKE_DATE({0}, {1}, {2})"))) }
inventory::submit! { Function("today", "Dates", Doc("today()", "Today's date, worked out again each time the steps run.", "date_diff(signup_date, today(), \"day\")"), (0, 0), Returns::Is(Type::Date), today, Code(Render::Template("pd.Series(pd.Timestamp.today().normalize(), index=df.index)"), Render::Template("pl.lit(datetime.date.today())"), Render::Template("CURRENT_DATE"))) }
inventory::submit! { Function("date_diff", "Dates", Doc("date_diff(start, end, unit)", "Whole days, weeks, hours, months, quarters or years from start to end; days by default.", "date_diff(order_date, ship_date, \"day\")"), (2, 3), Returns::Is(Type::Number), date_diff, Code(Render::Custom(differenced), Render::Custom(differenced), Render::Custom(differenced))) }
inventory::submit! { Function("add_days", "Dates", Doc("add_days(date, count)", "The date moved by a number of days, back when negative.", "add_days(order_date, 30)"), (2, 2), Returns::Is(Type::Date), add_days, Code(Render::Template("({0} + pd.to_timedelta({1}, unit=\"D\"))"), Render::Template("({0} + pl.duration(days={1}))"), Render::Template("({0} + INTERVAL ({1}) DAY)"))) }
inventory::submit! { Function("add_months", "Dates", Doc("add_months(date, count)", "The date moved by whole months, kept within the month's last day.", "add_months(start_date, 12)"), (2, 2), Returns::Is(Type::Date), add_months, Code(Render::Custom(months_added), Render::Custom(months_added), Render::Custom(months_added))) }
inventory::submit! { Function("trunc_date", "Dates", Doc("trunc_date(date, unit)", "The first day of the date's day, week, month, quarter or year; month by default.", "trunc_date(order_date, \"quarter\")"), (1, 2), Returns::Is(Type::Date), trunc_date, Code(Render::Custom(truncated), Render::Custom(truncated), Render::Custom(truncated))) }
