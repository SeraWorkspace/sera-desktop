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

pub const PARSE_NUMBER: &str = r#"def parse_number(value, locale="auto"):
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
    negative = (text.startswith("(") and text.endswith(")")) or "-" in head or "\u2212" in head or text.endswith("-")
    dot, comma = digits.rfind("."), digits.rfind(",")
    if locale in ("en", "ch"):
        decimal = "."
    elif locale in ("fr", "de"):
        decimal = ","
    elif dot >= 0 and comma >= 0:
        decimal = "." if dot > comma else ","
    elif comma >= 0:
        decimal = "," if digits.count(",") == 1 and len(digits) - comma - 1 != 3 else ""
    elif dot >= 0:
        decimal = "." if digits.count(".") == 1 else ""
    else:
        decimal = ""
    number = float("".join("." if c == decimal else c for c in digits if c.isdigit() or c == decimal))
    number = -number if negative else number
    return number / 100 if "%" in text else number"#;

fn decimal(digits: &str, locale: &str) -> Option<char> {
    let (dot, comma) = (digits.rfind('.'), digits.rfind(','));
    match locale {
        "en" | "ch" => Some('.'),
        "fr" | "de" => Some(','),
        _ => match (dot, comma) {
            (Some(d), Some(c)) => Some(if d > c { '.' } else { ',' }),
            (None, Some(c)) => {
                (digits.matches(',').count() == 1 && digits.len() - c - 1 != 3).then_some(',')
            }
            (Some(_), None) => (digits.matches('.').count() == 1).then_some('.'),
            (None, None) => None,
        },
    }
}

pub fn amount(text: &str, locale: &str) -> Option<f64> {
    let text = text.trim();
    let first = text.find(|c: char| c.is_ascii_digit())?;
    let digits: String = text
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect();
    let head = &text[..first];
    let negative = (text.starts_with('(') && text.ends_with(')'))
        || head.contains(['-', '\u{2212}'])
        || text.ends_with('-');
    let mark = decimal(&digits, locale);
    let plain: String = digits
        .chars()
        .filter_map(|c| match c {
            d if d.is_ascii_digit() => Some(d),
            c if Some(c) == mark => Some('.'),
            _ => None,
        })
        .collect();
    let number: f64 = plain.parse().ok()?;
    let number = if negative { -number } else { number };
    Some(if text.contains('%') {
        number / 100.0
    } else {
        number
    })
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

fn month_name(text: &str) -> Option<(u32, usize)> {
    let word: String = text.chars().take_while(|c| c.is_alphabetic()).collect();
    let lower = word.to_lowercase();
    let found = MONTHS.iter().position(|names| {
        names.iter().any(|name| {
            lower.starts_with(name) || (lower.chars().count() >= 3 && name.starts_with(&lower))
        })
    })?;
    Some((found as u32 + 1, word.len()))
}

fn digits(text: &str, max: usize) -> Option<(i64, usize)> {
    let taken: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .take(max)
        .collect();
    (!taken.is_empty()).then(|| (taken.parse().unwrap_or(0), taken.len()))
}

pub fn pattern(text: &str, format: &str) -> Option<f64> {
    let (mut year, mut month, mut day) = (1970i64, 1u32, 1u32);
    let (mut hour, mut minute, mut second) = (0i64, 0i64, 0i64);
    let mut rest = text.trim();
    let mut spec = format.chars().peekable();
    while let Some(c) = spec.next() {
        match c {
            '%' => {
                let code = spec.next()?;
                let (value, used) = match code {
                    'Y' => digits(rest, 4)?,
                    'y' => digits(rest, 2)
                        .map(|(y, n)| (if y < 70 { 2000 + y } else { 1900 + y }, n))?,
                    'm' | 'd' | 'e' | 'H' | 'M' | 'S' => digits(rest, 2)?,
                    'b' | 'B' => month_name(rest).map(|(m, n)| (i64::from(m), n))?,
                    _ => return None,
                };
                match code {
                    'Y' | 'y' => year = value,
                    'm' | 'b' | 'B' => month = u32::try_from(value).ok()?,
                    'd' | 'e' => day = u32::try_from(value).ok()?,
                    'H' => hour = value,
                    'M' => minute = value,
                    _ => second = value,
                }
                rest = rest.get(used..)?;
            }
            ' ' => rest = rest.trim_start(),
            literal => rest = rest.strip_prefix(literal)?,
        }
    }
    let valid = rest.trim().is_empty()
        && (1..=12).contains(&month)
        && day >= 1
        && day <= days_in(year, month)
        && hour < 24
        && minute < 60
        && second < 61;
    valid.then(|| {
        (days_from_civil(year, month, day) as f64) * DAY
            + ((hour * 3600 + minute * 60 + second) * 1000) as f64
    })
}

pub fn moment(text: &str, format: &str) -> Option<f64> {
    match format {
        "" | "auto" => FORMATS
            .iter()
            .find_map(|f| f.parse(text))
            .map(|(ms, _)| ms)
            .or_else(|| PATTERNS.iter().find_map(|spec| pattern(text, spec))),
        id if !id.contains('%') => FORMATS
            .iter()
            .find(|f| f.id() == id)?
            .parse(text)
            .map(|(ms, _)| ms),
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
    args[1..]
        .chunks(2)
        .find(|pair| pair.len() == 2 && compare(value, &pair[0]) == Some(Ordering::Equal))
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

pub fn tidy(text: &str, options: &str) -> String {
    let wants = |name: &str| options.split([' ', ',']).any(|o| o.trim() == name);
    let mut out: String = match wants("unicode") {
        true => text.nfkc().collect(),
        false => text.to_owned(),
    };
    if wants("accents") {
        out = out.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    }
    if wants("spaces") {
        out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    match () {
        _ if wants("lower") => out.to_lowercase(),
        _ if wants("upper") => out.to_uppercase(),
        _ if wants("title") => titled(&out),
        _ => out,
    }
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
    let locale = args.get(1).map_or("\"auto\"".to_owned(), Arg::python);
    match language {
        Language::Pandas => format!("{}.map(lambda v: parse_number(v, {locale}))", args[0].code),
        Language::Polars => format!(
            "{}.map_elements(lambda v: parse_number(v, {locale}), return_dtype=pl.Float64)",
            args[0].code
        ),
        Language::Sql => format!("TRY_CAST(REPLACE({}, ',', '.') AS DOUBLE)", args[0].code),
    }
}

fn dates(language: Language, args: &[Arg]) -> String {
    let column = &args[0].code;
    let format = args.get(1).and_then(Arg::raw).unwrap_or("auto");
    let strftime = match format {
        "day-month-year" => Some("%d/%m/%Y"),
        "month-day-year" => Some("%m/%d/%Y"),
        spec if spec.contains('%') => Some(spec),
        _ => None,
    };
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

fn recoded(language: Language, args: &[Arg]) -> String {
    let pairs: Vec<(String, String)> = args[1..]
        .chunks(2)
        .filter(|pair| pair.len() == 2)
        .map(|pair| (pair[0].python(), pair[1].python()))
        .collect();
    let mapping = format!(
        "{{{}}}",
        pairs
            .iter()
            .map(|(from, to)| format!("{from}: {to}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    match language {
        Language::Pandas | Language::Polars => format!("{}.replace({mapping})", args[0].code),
        Language::Sql => format!(
            "CASE {} {} ELSE {} END",
            args[0].code,
            args[1..]
                .chunks(2)
                .filter(|pair| pair.len() == 2)
                .map(|pair| format!("WHEN {} THEN {}", pair[0].code, pair[1].code))
                .collect::<Vec<_>>()
                .join(" "),
            args[0].code
        ),
    }
}

fn tidied(language: Language, args: &[Arg]) -> String {
    let options = args.get(1).and_then(Arg::raw).unwrap_or("spaces");
    let wants = |name: &str| options.split([' ', ',']).any(|o| o.trim() == name);
    let steps: [(&str, &str, &str, &str); 6] = [
        (
            "unicode",
            r#".str.normalize("NFKC")"#,
            r#".str.normalize("NFKC")"#,
            "{}",
        ),
        (
            "accents",
            r#".str.normalize("NFKD").str.encode("ascii", "ignore").str.decode("ascii")"#,
            r#".str.normalize("NFKD").str.replace_all(r"\p{Mn}", "")"#,
            "STRIP_ACCENTS({})",
        ),
        (
            "spaces",
            r#".str.strip().str.replace(r"\s+", " ", regex=True)"#,
            r#".str.strip_chars().str.replace_all(r"\s+", " ")"#,
            "TRIM(REGEXP_REPLACE({}, '\\s+', ' ', 'g'))",
        ),
        ("lower", ".str.lower()", ".str.to_lowercase()", "LOWER({})"),
        ("upper", ".str.upper()", ".str.to_uppercase()", "UPPER({})"),
        (
            "title",
            ".str.title()",
            ".str.to_titlecase()",
            "INITCAP({})",
        ),
    ];
    let picked = steps.iter().filter(|step| wants(step.0));
    match language {
        Language::Pandas => format!(
            "{}{}",
            args[0].code,
            picked.map(|s| s.1).collect::<String>()
        ),
        Language::Polars => format!(
            "{}{}",
            args[0].code,
            picked.map(|s| s.2).collect::<String>()
        ),
        Language::Sql => picked.fold(args[0].code.clone(), |code, step| {
            step.3.replace("{}", &code)
        }),
    }
}

inventory::submit! { Check("recode", paired) }
inventory::submit! { Check("parse_number", known) }

inventory::submit! { Function("parse_number", "Text", Doc("parse_number(text, format)", "The number written in the text, with its currency, thousands, percent sign or brackets for a negative; the format is auto, en, fr, de or ch.", "parse_number(\"1 234,56 €\", \"fr\")"), (1, 2), Returns::Is(Type::Number), parse_number, Code(Render::Custom(numbers), Render::Custom(numbers), Render::Custom(numbers))) }
inventory::submit! { Function("parse_date", "Dates", Doc("parse_date(text, format)", "The date written in the text, in a format such as \"%d/%m/%Y\" or \"%d %b %Y\", detected when left out.", "parse_date(\"31/01/2025\", \"%d/%m/%Y\")"), (1, 2), Returns::Is(Type::Date), parse_date, Code(Render::Custom(dates), Render::Custom(dates), Render::Custom(dates))) }
inventory::submit! { Function("recode", "Logic", Doc("recode(value, find, write, …)", "The value replaced by the one paired with it, kept as it is when it has no pair.", "recode(country, \"FR\", \"France\", \"DE\", \"Germany\")"), (3, MANY), Returns::First, recode, Code(Render::Custom(recoded), Render::Custom(recoded), Render::Custom(recoded))) }
inventory::submit! { Function("clean_text", "Text", Doc("clean_text(text, options)", "The text tidied by any of: unicode, accents, spaces, lower, upper, title.", "clean_text(city, \"accents spaces title\")"), (1, 2), Returns::Is(Type::Text), clean_text, Code(Render::Custom(tidied), Render::Custom(tidied), Render::Custom(tidied))) }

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
