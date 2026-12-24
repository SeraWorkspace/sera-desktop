use std::cmp::Ordering;

use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

use super::{
    code::{Arg, Code, Language, Render},
    function::{argument, Check, Doc, Function, Returns, MANY},
    operator::compare,
    parse::Expr,
    value::{finite, owned, Type, Value, DAY},
};
use crate::store::date::{days_from_civil, days_in, FORMATS};

pub const LOCALES: [&str; 5] = ["auto", "en", "fr", "de", "ch"];

pub const PATTERNS: [&str; 7] = [
    "%d %b %Y", "%d %B %Y", "%b %d %Y", "%d.%m.%y", "%d/%m/%y", "%Y%m%d", "%d-%b-%Y",
];

pub const PARSE_NUMBER: &str = r#"DECIMALS = {"en": ".", "ch": ".", "fr": ",", "de": ","}


def guess_decimal(digits):
    dot, comma = digits.rfind("."), digits.rfind(",")

    if dot >= 0 and comma >= 0:
        return "." if dot > comma else ","

    if comma >= 0:
        lone = digits.count(",") == 1 and len(digits) - comma - 1 != 3
        return "," if lone else ""

    if dot >= 0:
        return "." if digits.count(".") == 1 else ""

    return ""


def parse_number(value, locale="auto"):
    import re

    if value is None or value != value:
        return None

    if isinstance(value, (int, float)):
        return float(value)

    text = str(value).strip()
    first = re.search(r"\d", text)

    if not first:
        return None

    digits = re.sub(r"[^0-9.,]", "", text)
    head = text[: first.start()]

    bracketed = text.startswith("(") and text.endswith(")")
    signed = "-" in head or "\u2212" in head or text.endswith("-")

    decimal = DECIMALS.get(locale) or guess_decimal(digits)
    kept = (c for c in digits if c.isdigit() or c == decimal)
    number = float("".join("." if c == decimal else c for c in kept))

    if bracketed or signed:
        number = -number

    return number / 100 if "%" in text else number"#;

const DECIMALS: [(&str, char); 4] = [("en", '.'), ("ch", '.'), ("fr", ','), ("de", ',')];

fn guessed(digits: &str) -> Option<char> {
    let (dot, comma) = (digits.rfind('.'), digits.rfind(','));

    match (dot, comma) {
        (Some(d), Some(c)) => Some(if d > c { '.' } else { ',' }),

        (None, Some(c)) => {
            let lone = digits.matches(',').count() == 1 && digits.len() - c - 1 != 3;
            lone.then_some(',')
        }

        (Some(_), None) => (digits.matches('.').count() == 1).then_some('.'),

        (None, None) => None,
    }
}

fn decimal(digits: &str, locale: &str) -> Option<char> {
    DECIMALS
        .iter()
        .find(|(name, _)| *name == locale)
        .map(|(_, mark)| *mark)
        .or_else(|| guessed(digits))
}

pub fn amount(text: &str, locale: &str) -> Option<f64> {
    let text = text.trim();
    let first = text.find(|c: char| c.is_ascii_digit())?;

    let digits: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect();

    let head = &text[..first];
    let bracketed = text.starts_with('(') && text.ends_with(')');
    let signed = head.contains(['-', '\u{2212}']) || text.ends_with('-');

    let mark = decimal(&digits, locale);
    let plain: String = digits
        .chars()
        .filter_map(|c| match c {
            d if d.is_ascii_digit() => Some(d),
            c if Some(c) == mark => Some('.'),
            _ => None,
        })
        .collect();

    let mut number: f64 = plain.parse().ok()?;

    if bracketed || signed {
        number = -number;
    }

    match text.contains('%') {
        true => Some(number / 100.0),
        false => Some(number),
    }
}

const MONTHS: [[&str; 2]; 12] = [
    ["jan", "janv"],
    ["feb", "fév"],
    ["mar", "mars"],
    ["apr", "avr"],
    ["may", "mai"],
    ["jun", "juin"],
    ["jul", "juil"],
    ["aug", "août"],
    ["sep", "sept"],
    ["oct", "oct"],
    ["nov", "nov"],
    ["dec", "déc"],
];

fn digits(text: &str, max: usize) -> Option<(i64, usize)> {
    let taken: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .take(max)
        .collect();

    (!taken.is_empty()).then(|| (taken.parse().unwrap_or(0), taken.len()))
}

fn year(text: &str) -> Option<(i64, usize)> {
    digits(text, 4)
}

fn century(text: &str) -> Option<(i64, usize)> {
    let (short, used) = digits(text, 2)?;
    let year = if short < 70 {
        2000 + short
    } else {
        1900 + short
    };

    Some((year, used))
}

fn pair(text: &str) -> Option<(i64, usize)> {
    digits(text, 2)
}

fn month_name(text: &str) -> Option<(i64, usize)> {
    let word: String = text.chars().take_while(|c| c.is_alphabetic()).collect();
    let lower = word.to_lowercase();
    let long = lower.chars().count() >= 3;

    let found = MONTHS.iter().position(|names| {
        names
            .iter()
            .any(|name| lower.starts_with(name) || (long && name.starts_with(&lower)))
    })?;

    Some((found as i64 + 1, word.len()))
}

#[derive(Clone, Copy)]
struct Stamp {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
}

impl Default for Stamp {
    fn default() -> Self {
        Self {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
            second: 0,
        }
    }
}

impl Stamp {
    fn moment(&self) -> Option<f64> {
        let month = u32::try_from(self.month)
            .ok()
            .filter(|m| (1..=12).contains(m))?;
        let day = u32::try_from(self.day)
            .ok()
            .filter(|d| *d >= 1 && *d <= days_in(self.year, month))?;

        let clock = self.hour < 24 && self.minute < 60 && self.second < 61;
        let seconds = self.hour * 3600 + self.minute * 60 + self.second;

        clock.then(|| days_from_civil(self.year, month, day) as f64 * DAY + (seconds * 1000) as f64)
    }
}

type Read = fn(&str) -> Option<(i64, usize)>;

type Write = fn(&mut Stamp, i64);

struct Directive(char, Read, Write);

const DIRECTIVES: [Directive; 9] = [
    Directive('Y', year, |s, v| s.year = v),
    Directive('y', century, |s, v| s.year = v),
    Directive('m', pair, |s, v| s.month = v),
    Directive('b', month_name, |s, v| s.month = v),
    Directive('B', month_name, |s, v| s.month = v),
    Directive('d', pair, |s, v| s.day = v),
    Directive('H', pair, |s, v| s.hour = v),
    Directive('M', pair, |s, v| s.minute = v),
    Directive('S', pair, |s, v| s.second = v),
];

pub fn pattern(text: &str, format: &str) -> Option<f64> {
    let mut stamp = Stamp::default();
    let mut rest = text.trim();
    let mut spec = format.chars();

    while let Some(c) = spec.next() {
        rest = match c {
            '%' => {
                let code = spec.next()?;
                let directive = DIRECTIVES.iter().find(|d| d.0 == code)?;
                let (value, used) = (directive.1)(rest)?;

                (directive.2)(&mut stamp, value);
                rest.get(used..)?
            }

            ' ' => rest.trim_start(),

            literal => rest.strip_prefix(literal)?,
        };
    }

    match rest.trim().is_empty() {
        true => stamp.moment(),
        false => None,
    }
}

pub fn moment(text: &str, format: &str) -> Option<f64> {
    let named = |id: &str| FORMATS.iter().find(|f| f.id() == id);

    match format {
        "" | "auto" => FORMATS
            .iter()
            .find_map(|f| f.parse(text))
            .map(|(ms, _)| ms)
            .or_else(|| PATTERNS.iter().find_map(|spec| pattern(text, spec))),

        id if !id.contains('%') => named(id)?.parse(text).map(|(ms, _)| ms),

        spec => pattern(text, spec),
    }
}

fn option<'a>(args: &'a [Value], at: usize, fallback: &'a str) -> String {
    args.get(at)
        .and_then(Value::text)
        .map_or(fallback.to_owned(), |t| t.trim().to_owned())
}

fn parse_number<'a>(args: &[Value<'a>]) -> Value<'a> {
    let locale = option(args, 1, "auto");

    match argument(args, 0) {
        Value::Number(n) => Value::Number(*n),
        value => finite(value.text().and_then(|text| amount(&text, &locale))),
    }
}

fn parse_date<'a>(args: &[Value<'a>]) -> Value<'a> {
    let format = option(args, 1, "auto");

    match argument(args, 0) {
        Value::Date(ms) => Value::Date(*ms),
        value => value
            .text()
            .and_then(|text| moment(&text, &format))
            .map_or(Value::Null, Value::Date),
    }
}

fn recode<'a>(args: &[Value<'a>]) -> Value<'a> {
    let value = argument(args, 0);
    let matches =
        |pair: &&[Value<'a>]| pair.len() == 2 && compare(value, &pair[0]) == Some(Ordering::Equal);

    args[1..]
        .chunks(2)
        .find(matches)
        .map_or_else(|| value.clone(), |pair| pair[1].clone())
}

pub fn titled(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut previous = false;

    for c in text.chars() {
        match c.is_alphabetic() {
            true if previous => out.extend(c.to_lowercase()),
            true => out.extend(c.to_uppercase()),
            false => out.push(c),
        }

        previous = c.is_alphabetic();
    }

    out
}

fn unicode(text: &str) -> String {
    text.nfkc().collect()
}

fn accents(text: &str) -> String {
    text.nfkd().filter(|c| !is_combining_mark(*c)).collect()
}

fn spaces(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn lower(text: &str) -> String {
    text.to_lowercase()
}

fn upper(text: &str) -> String {
    text.to_uppercase()
}

struct Tidy(
    &'static str,
    fn(&str) -> String,
    &'static str,
    &'static str,
    &'static str,
);

const TIDIES: [Tidy; 6] = [
    Tidy(
        "unicode",
        unicode,
        r#".str.normalize("NFKC")"#,
        r#".str.normalize("NFKC")"#,
        "{}",
    ),
    Tidy(
        "accents",
        accents,
        r#".str.normalize("NFKD").str.encode("ascii", "ignore").str.decode("ascii")"#,
        r#".str.normalize("NFKD").str.replace_all(r"\p{Mn}", "")"#,
        "STRIP_ACCENTS({})",
    ),
    Tidy(
        "spaces",
        spaces,
        r#".str.strip().str.replace(r"\s+", " ", regex=True)"#,
        r#".str.strip_chars().str.replace_all(r"\s+", " ")"#,
        "TRIM(REGEXP_REPLACE({}, '\\s+', ' ', 'g'))",
    ),
    Tidy(
        "lower",
        lower,
        ".str.lower()",
        ".str.to_lowercase()",
        "LOWER({})",
    ),
    Tidy(
        "upper",
        upper,
        ".str.upper()",
        ".str.to_uppercase()",
        "UPPER({})",
    ),
    Tidy(
        "title",
        titled,
        ".str.title()",
        ".str.to_titlecase()",
        "INITCAP({})",
    ),
];

fn wanted(options: &str) -> impl Iterator<Item = &'static Tidy> + '_ {
    let asked: Vec<&str> = options.split([' ', ',']).map(str::trim).collect();
    let cases = ["lower", "upper", "title"];
    let case = asked.iter().find(|o| cases.contains(o)).copied();

    TIDIES
        .iter()
        .filter(move |tidy| asked.contains(&tidy.0))
        .filter(move |tidy| !cases.contains(&tidy.0) || Some(tidy.0) == case)
}

pub fn tidy(text: &str, options: &str) -> String {
    wanted(options).fold(text.to_owned(), |out, step| (step.1)(&out))
}

fn clean_text<'a>(args: &[Value<'a>]) -> Value<'a> {
    let options = option(args, 1, "spaces");

    argument(args, 0)
        .text()
        .map_or(Value::Null, |text| owned(tidy(&text, &options)))
}

fn paired(args: &[Expr]) -> Result<(), String> {
    match args.len() % 2 {
        1 => Ok(()),
        _ => Err("recode takes a value then pairs of what to find and what to write".into()),
    }
}

fn known(args: &[Expr]) -> Result<(), String> {
    match args.get(1) {
        Some(Expr::Text(locale)) if !LOCALES.contains(&locale.as_str()) => Err(format!(
            "{locale} is not a number format; use {}",
            LOCALES.join(", ")
        )),
        _ => Ok(()),
    }
}

fn numbers(language: Language, args: &[Arg]) -> String {
    let column = &args[0].code;
    let locale = args.get(1).map_or("\"auto\"".to_owned(), Arg::python);
    let call = format!("lambda v: parse_number(v, {locale})");

    match language {
        Language::Pandas => format!("{column}.map({call})"),
        Language::Polars => format!("{column}.map_elements({call}, return_dtype=pl.Float64)"),
        Language::Sql => format!("TRY_CAST(REPLACE({column}, ',', '.') AS DOUBLE)"),
    }
}

const STRFTIME: [(&str, &str); 2] = [
    ("day-month-year", "%d/%m/%Y"),
    ("month-day-year", "%m/%d/%Y"),
];

fn dates(language: Language, args: &[Arg]) -> String {
    let column = &args[0].code;
    let format = args.get(1).and_then(Arg::raw).unwrap_or("auto");

    let named = STRFTIME
        .iter()
        .find(|(id, _)| *id == format)
        .map(|(_, spec)| *spec);
    let strftime = named.or_else(|| format.contains('%').then_some(format));

    match (language, strftime) {
        (Language::Pandas, Some(spec)) if format.contains('%') => format!(
            "pd.to_datetime({column}, format={}, errors=\"coerce\")",
            crate::code::literal(spec)
        ),

        (Language::Pandas, Some(_)) if format == "day-month-year" => {
            format!("pd.to_datetime({column}, dayfirst=True, errors=\"coerce\")")
        }

        (Language::Pandas, _) => format!("pd.to_datetime({column}, errors=\"coerce\")"),

        (Language::Polars, Some(spec)) => format!(
            "{column}.str.to_datetime({}, strict=False)",
            crate::code::literal(spec)
        ),

        (Language::Polars, None) => format!("{column}.str.to_datetime(strict=False)"),

        (Language::Sql, Some(spec)) => format!("TRY_STRPTIME({column}, '{spec}')"),

        (Language::Sql, None) => format!("TRY_CAST({column} AS TIMESTAMP)"),
    }
}

fn pairs(args: &[Arg]) -> impl Iterator<Item = (&Arg, &Arg)> {
    args[1..]
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| (&pair[0], &pair[1]))
}

fn recoded(language: Language, args: &[Arg]) -> String {
    let column = &args[0].code;

    match language {
        Language::Pandas | Language::Polars => {
            let entries: Vec<String> = pairs(args)
                .map(|(from, to)| format!("{}: {}", from.python(), to.python()))
                .collect();

            format!("{column}.replace({{{}}})", entries.join(", "))
        }

        Language::Sql => {
            let branches: Vec<String> = pairs(args)
                .map(|(from, to)| format!("WHEN {} THEN {}", from.code, to.code))
                .collect();

            format!("CASE {column} {} ELSE {column} END", branches.join(" "))
        }
    }
}

fn tidied(language: Language, args: &[Arg]) -> String {
    let options = args.get(1).and_then(Arg::raw).unwrap_or("spaces");
    let column = args[0].code.clone();

    match language {
        Language::Pandas => wanted(options).fold(column, |code, step| code + step.2),
        Language::Polars => wanted(options).fold(column, |code, step| code + step.3),
        Language::Sql => wanted(options).fold(column, |code, step| step.4.replace("{}", &code)),
    }
}

inventory::submit! { Check("recode", paired) }

inventory::submit! { Check("parse_number", known) }

inventory::submit! {
    Function(
        "parse_number",
        "Text",
        Doc(
            "parse_number(text, format)",
            "The number written in the text, with its currency, thousands, percent sign or \
             brackets for a negative; the format is auto, en, fr, de or ch.",
            "parse_number(\"1 234,56 €\", \"fr\")",
        ),
        (1, 2),
        Returns::Is(Type::Number),
        parse_number,
        Code(
            Render::Custom(numbers),
            Render::Custom(numbers),
            Render::Custom(numbers),
        ),
    )
}

inventory::submit! {
    Function(
        "parse_date",
        "Dates",
        Doc(
            "parse_date(text, format)",
            "The date written in the text, in a format such as \"%d/%m/%Y\" or \
             \"%d %b %Y\", detected when left out.",
            "parse_date(\"31/01/2025\", \"%d/%m/%Y\")",
        ),
        (1, 2),
        Returns::Is(Type::Date),
        parse_date,
        Code(
            Render::Custom(dates),
            Render::Custom(dates),
            Render::Custom(dates),
        ),
    )
}

inventory::submit! {
    Function(
        "recode",
        "Logic",
        Doc(
            "recode(value, find, write, …)",
            "The value replaced by the one paired with it, kept as it is when it has no pair.",
            "recode(country, \"FR\", \"France\", \"DE\", \"Germany\")",
        ),
        (3, MANY),
        Returns::First,
        recode,
        Code(
            Render::Custom(recoded),
            Render::Custom(recoded),
            Render::Custom(recoded),
        ),
    )
}

inventory::submit! {
    Function(
        "clean_text",
        "Text",
        Doc(
            "clean_text(text, options)",
            "The text tidied by any of: unicode, accents, spaces, lower, upper, title.",
            "clean_text(city, \"accents spaces title\")",
        ),
        (1, 2),
        Returns::Is(Type::Text),
        clean_text,
        Code(
            Render::Custom(tidied),
            Render::Custom(tidied),
            Render::Custom(tidied),
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_with_their_locale_currency_and_sign() {
        let read = |text: &str, locale: &str| amount(text, locale);
        assert_eq!(read("1 234,56 €", "fr"), Some(1234.56));
        assert_eq!(read("1\u{202f}234,56 €", "auto"), Some(1234.56));
        assert_eq!(read("12,5 %", "auto"), Some(0.125));
        assert_eq!(read("(1,200)", "auto"), Some(-1200.0));
        assert_eq!(read("$1,234.50", "en"), Some(1234.5));
        assert_eq!(read("1.234,5", "auto"), Some(1234.5));
        assert_eq!(read("1.234.567", "auto"), Some(1_234_567.0));
        assert_eq!(read("-€12", "auto"), Some(-12.0));
        assert_eq!(read("1200-", "auto"), Some(-1200.0));
        assert_eq!(read("1'234.5", "ch"), Some(1234.5));
        assert_eq!(read("n/a", "auto"), None);
    }

    #[test]
    fn dates_read_with_a_format_or_detected() {
        let day = |y, m, d| days_from_civil(y, m, d) as f64 * DAY;
        assert_eq!(moment("31/01/2025", "%d/%m/%Y"), Some(day(2025, 1, 31)));
        assert_eq!(moment("31 Jan 2025", "%d %b %Y"), Some(day(2025, 1, 31)));
        assert_eq!(moment("3 février 25", "%d %B %y"), Some(day(2025, 2, 3)));
        assert_eq!(
            moment("2025-01-31 08:30:00", "%Y-%m-%d %H:%M:%S"),
            Some(day(2025, 1, 31) + 8.5 * 3_600_000.0)
        );
        assert_eq!(moment("31/02/2025", "%d/%m/%Y"), None);
        assert_eq!(moment("2025-01-31", "auto"), Some(day(2025, 1, 31)));
        assert_eq!(
            moment("31/01/2025", "day-month-year"),
            Some(day(2025, 1, 31))
        );
        assert_eq!(moment("7 Feb 2025", "auto"), Some(day(2025, 2, 7)));
    }

    #[test]
    fn text_is_tidied_option_by_option() {
        assert_eq!(
            tidy("  Évry   COURCOURONNES ", "accents spaces title"),
            "Evry Courcouronnes"
        );
        assert_eq!(tidy("ﬁne  café", "unicode spaces upper"), "FINE CAFÉ");
        assert_eq!(titled("o'neil-smith"), "O'Neil-Smith");
    }
}
