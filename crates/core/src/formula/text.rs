use std::{cell::RefCell, collections::HashMap};

use regex::Regex;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

use super::{
    code::{Arg, Code, Language, Render},
    function::{argument, Check, Doc, Function, Returns, MANY},
    parse::Expr,
    value::{finite, owned, Type, Value},
};

thread_local! {
    static PATTERNS: RefCell<HashMap<String, Option<Regex>>> = RefCell::new(HashMap::new());
}

fn pattern<R>(text: &str, work: impl FnOnce(&Regex) -> R) -> Option<R> {
    PATTERNS.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache
            .entry(text.to_owned())
            .or_insert_with(|| Regex::new(text).ok())
            .as_ref()
            .map(work)
    })
}

fn mapped<'a>(args: &[Value<'a>], op: impl FnOnce(&str) -> String) -> Value<'a> {
    argument(args, 0)
        .text()
        .map_or(Value::Null, |text| owned(op(&text)))
}

fn count(value: &Value) -> Option<usize> {
    value
        .number()
        .filter(|n| *n >= 0.0)
        .map(|n| n.round() as usize)
}

fn length<'a>(args: &[Value<'a>]) -> Value<'a> {
    finite(
        argument(args, 0)
            .text()
            .map(|text| text.chars().count() as f64),
    )
}

fn lower<'a>(args: &[Value<'a>]) -> Value<'a> {
    mapped(args, str::to_lowercase)
}

fn upper<'a>(args: &[Value<'a>]) -> Value<'a> {
    mapped(args, str::to_uppercase)
}

fn trim<'a>(args: &[Value<'a>]) -> Value<'a> {
    mapped(args, |text| text.trim().to_owned())
}

fn left<'a>(args: &[Value<'a>]) -> Value<'a> {
    match count(argument(args, 1)) {
        Some(n) => mapped(args, |text| text.chars().take(n).collect()),
        None => Value::Null,
    }
}

fn right<'a>(args: &[Value<'a>]) -> Value<'a> {
    match count(argument(args, 1)) {
        Some(n) => mapped(args, |text| {
            let total = text.chars().count();
            text.chars().skip(total.saturating_sub(n)).collect()
        }),
        None => Value::Null,
    }
}

fn mid<'a>(args: &[Value<'a>]) -> Value<'a> {
    match (count(argument(args, 1)), count(argument(args, 2))) {
        (Some(start), Some(n)) => mapped(args, |text| {
            text.chars().skip(start.saturating_sub(1)).take(n).collect()
        }),
        _ => Value::Null,
    }
}

fn concat<'a>(args: &[Value<'a>]) -> Value<'a> {
    owned(
        args.iter()
            .filter_map(|value| value.text().map(|t| t.into_owned()))
            .collect(),
    )
}

fn replace<'a>(args: &[Value<'a>]) -> Value<'a> {
    match (argument(args, 1).text(), argument(args, 2).text()) {
        (Some(from), Some(to)) if !from.is_empty() => {
            mapped(args, |text| text.replace(from.as_ref(), &to))
        }
        _ => argument(args, 0).clone(),
    }
}

fn tested<'a>(args: &[Value<'a>], test: fn(&str, &str) -> bool) -> Value<'a> {
    match (argument(args, 0).text(), argument(args, 1).text()) {
        (Some(text), Some(part)) => Value::Bool(test(&text, &part)),
        _ => Value::Null,
    }
}

fn contains<'a>(args: &[Value<'a>]) -> Value<'a> {
    tested(args, |text, part| text.contains(part))
}

fn starts_with<'a>(args: &[Value<'a>]) -> Value<'a> {
    tested(args, |text, part| text.starts_with(part))
}

fn ends_with<'a>(args: &[Value<'a>]) -> Value<'a> {
    tested(args, |text, part| text.ends_with(part))
}

fn split_part<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(text), Some(separator), Some(index)) = (
        argument(args, 0).text(),
        argument(args, 1).text(),
        count(argument(args, 2)),
    ) else {
        return Value::Null;
    };
    match separator.is_empty() || index == 0 {
        true => Value::Null,
        false => text
            .split(separator.as_ref())
            .nth(index - 1)
            .map_or(Value::Null, |part| owned(part.trim().to_owned())),
    }
}

fn regex_extract<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(text), Some(expression)) = (argument(args, 0).text(), argument(args, 1).text())
    else {
        return Value::Null;
    };
    let group = args.get(2).and_then(count);
    pattern(&expression, |re| {
        let found = re.captures(&text)?;
        let index = group.unwrap_or(usize::from(re.captures_len() > 1));
        found.get(index).map(|m| m.as_str().to_owned())
    })
    .flatten()
    .map_or(Value::Null, owned)
}

fn regex_replace<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(text), Some(expression), Some(with)) = (
        argument(args, 0).text(),
        argument(args, 1).text(),
        argument(args, 2).text(),
    ) else {
        return argument(args, 0).clone();
    };
    pattern(&expression, |re| {
        re.replace_all(&text, with.as_ref()).into_owned()
    })
    .map_or(Value::Null, owned)
}

fn regex_match<'a>(args: &[Value<'a>]) -> Value<'a> {
    let (Some(text), Some(expression)) = (argument(args, 0).text(), argument(args, 1).text())
    else {
        return Value::Null;
    };
    pattern(&expression, |re| re.is_match(&text)).map_or(Value::Null, Value::Bool)
}

pub fn plain(text: &str) -> String {
    text.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn normalize<'a>(args: &[Value<'a>]) -> Value<'a> {
    mapped(args, plain)
}

fn text<'a>(args: &[Value<'a>]) -> Value<'a> {
    mapped(args, str::to_owned)
}

fn number<'a>(args: &[Value<'a>]) -> Value<'a> {
    finite(argument(args, 0).number())
}

fn valid(args: &[Expr]) -> Result<(), String> {
    match args.get(1) {
        Some(Expr::Text(expression)) => Regex::new(expression)
            .map(|_| ())
            .map_err(|_| format!("{expression} is not a valid pattern")),
        _ => Ok(()),
    }
}

fn texts(language: Language, args: &[Arg]) -> String {
    match language {
        Language::Pandas => format!(
            "({})",
            args.iter()
                .map(|arg| match arg.raw() {
                    Some(text) => crate::code::literal(text),
                    None => format!("{}.astype(str)", arg.code),
                })
                .collect::<Vec<_>>()
                .join(" + ")
        ),
        Language::Polars => format!("pl.concat_str([{}])", super::code::joined(args)),
        Language::Sql => format!("CONCAT({})", super::code::joined(args)),
    }
}

fn grouped(expression: &str) -> String {
    match expression.contains('(') {
        true => expression.to_owned(),
        false => format!("({expression})"),
    }
}

fn extracted(language: Language, args: &[Arg]) -> String {
    let expression = args[1].raw().map(str::to_owned);
    match language {
        Language::Pandas => format!(
            "{}.str.extract({}, expand=False)",
            args[0].code,
            expression
                .as_deref()
                .map_or(args[1].code.clone(), |e| crate::code::literal(&grouped(e)))
        ),
        Language::Polars => format!(
            "{}.str.extract({}, {})",
            args[0].code,
            expression
                .as_deref()
                .map_or(args[1].code.clone(), crate::code::literal),
            args.get(2).map_or_else(
                || match expression.as_deref().is_some_and(|e| e.contains('(')) {
                    true => "1".to_owned(),
                    false => "0".to_owned(),
                },
                |arg| arg.code.clone()
            )
        ),
        Language::Sql => format!("REGEXP_EXTRACT({}, {})", args[0].code, args[1].code),
    }
}

fn substituted(_: Language, args: &[Arg]) -> String {
    let with = args[2].raw().map_or(args[2].code.clone(), |with| {
        let mut out = String::new();
        let mut chars = with.chars().peekable();
        while let Some(c) = chars.next() {
            match (c, chars.peek()) {
                ('$', Some(d)) if d.is_ascii_digit() => out.push('\\'),
                _ => out.push(c),
            }
        }
        crate::code::literal(&out)
    });
    format!(
        "{}.str.replace({}, {with}, regex=True)",
        args[0].code,
        args[1]
            .raw()
            .map_or(args[1].code.clone(), crate::code::literal)
    )
}

fn raw(_: Language, args: &[Arg]) -> String {
    let expression = args[1]
        .raw()
        .map_or(args[1].code.clone(), crate::code::literal);
    format!("{}.str.contains({expression})", args[0].code)
}

inventory::submit! { Check("regex_extract", valid) }
inventory::submit! { Check("regex_replace", valid) }
inventory::submit! { Check("regex_match", valid) }

inventory::submit! { Function("len", "Text", Doc("len(text)", "The number of characters.", "len(product_code)"), (1, 1), Returns::Is(Type::Number), length, Code(Render::Template("{0}.str.len()"), Render::Template("{0}.str.len_chars()"), Render::Template("LENGTH({0})"))) }
inventory::submit! { Function("lower", "Text", Doc("lower(text)", "The text in lower case.", "lower(email)"), (1, 1), Returns::Is(Type::Text), lower, Code(Render::Template("{0}.str.lower()"), Render::Template("{0}.str.to_lowercase()"), Render::Template("LOWER({0})"))) }
inventory::submit! { Function("upper", "Text", Doc("upper(text)", "The text in upper case.", "upper(country_code)"), (1, 1), Returns::Is(Type::Text), upper, Code(Render::Template("{0}.str.upper()"), Render::Template("{0}.str.to_uppercase()"), Render::Template("UPPER({0})"))) }
inventory::submit! { Function("trim", "Text", Doc("trim(text)", "The text without spaces at either end.", "trim(city)"), (1, 1), Returns::Is(Type::Text), trim, Code(Render::Template("{0}.str.strip()"), Render::Template("{0}.str.strip_chars()"), Render::Template("TRIM({0})"))) }
inventory::submit! { Function("left", "Text", Doc("left(text, count)", "The first characters of the text.", "left(postcode, 2)"), (2, 2), Returns::Is(Type::Text), left, Code(Render::Template("{0}.str[:{1}]"), Render::Template("{0}.str.head({1})"), Render::Template("LEFT({0}, {1})"))) }
inventory::submit! { Function("right", "Text", Doc("right(text, count)", "The last characters of the text.", "right(invoice, 4)"), (2, 2), Returns::Is(Type::Text), right, Code(Render::Template("{0}.str[-{1}:]"), Render::Template("{0}.str.tail({1})"), Render::Template("RIGHT({0}, {1})"))) }
inventory::submit! { Function("mid", "Text", Doc("mid(text, start, count)", "Characters from a position, counted from 1.", "mid(sku, 3, 4)"), (3, 3), Returns::Is(Type::Text), mid, Code(Render::Template("{0}.str.slice({1} - 1, {1} - 1 + {2})"), Render::Template("{0}.str.slice({1} - 1, {2})"), Render::Template("SUBSTRING({0}, {1}, {2})"))) }
inventory::submit! { Function("concat", "Text", Doc("concat(value, …)", "The values joined into one text, empty ones left out. a & b does the same.", "concat(first_name, \" \", last_name)"), (1, MANY), Returns::Is(Type::Text), concat, Code(Render::Custom(texts), Render::Custom(texts), Render::Custom(texts))) }
inventory::submit! { Function("replace", "Text", Doc("replace(text, find, with)", "The text with every occurrence of find replaced.", "replace(phone, \" \", \"\")"), (3, 3), Returns::Is(Type::Text), replace, Code(Render::Template("{0}.str.replace({1}, {2}, regex=False)"), Render::Template("{0}.str.replace_all({1}, {2}, literal=True)"), Render::Template("REPLACE({0}, {1}, {2})"))) }
inventory::submit! { Function("contains", "Text", Doc("contains(text, part)", "True where the text contains the part, case included.", "contains(product, \"Pro\")"), (2, 2), Returns::Is(Type::Bool), contains, Code(Render::Template("{0}.str.contains({1}, regex=False)"), Render::Template("{0}.str.contains({1}, literal=True)"), Render::Template("(POSITION({1} IN {0}) > 0)"))) }
inventory::submit! { Function("starts_with", "Text", Doc("starts_with(text, part)", "True where the text begins with the part.", "starts_with(sku, \"EU-\")"), (2, 2), Returns::Is(Type::Bool), starts_with, Code(Render::Template("{0}.str.startswith({1})"), Render::Template("{0}.str.starts_with({1})"), Render::Template("STARTS_WITH({0}, {1})"))) }
inventory::submit! { Function("ends_with", "Text", Doc("ends_with(text, part)", "True where the text ends with the part.", "ends_with(email, \".fr\")"), (2, 2), Returns::Is(Type::Bool), ends_with, Code(Render::Template("{0}.str.endswith({1})"), Render::Template("{0}.str.ends_with({1})"), Render::Template("({0} LIKE '%' || {1})"))) }
inventory::submit! { Function("split_part", "Text", Doc("split_part(text, separator, index)", "The part at the index, counted from 1, after splitting on the separator, spaces trimmed.", "split_part(\"Paris - 75001\", \"-\", 2)"), (3, 3), Returns::Is(Type::Text), split_part, Code(Render::Template("{0}.str.split({1}, regex=False).str[{2} - 1].str.strip()"), Render::Template("{0}.str.split({1}).list.get({2} - 1, null_on_oob=True).str.strip_chars()"), Render::Template("TRIM(SPLIT_PART({0}, {1}, {2}))"))) }
inventory::submit! { Function("regex_extract", "Text", Doc("regex_extract(text, pattern, group)", "The first match of the pattern, or of its first bracketed group.", "regex_extract(label, \"[A-Z]{2}-\\d+\")"), (2, 3), Returns::Is(Type::Text), regex_extract, Code(Render::Custom(extracted), Render::Custom(extracted), Render::Custom(extracted))) }
inventory::submit! { Function("regex_replace", "Text", Doc("regex_replace(text, pattern, with)", "Every match of the pattern replaced; $1 inserts the first group.", "regex_replace(phone, \"[^0-9]\", \"\")"), (3, 3), Returns::Is(Type::Text), regex_replace, Code(Render::Custom(substituted), Render::Template("{0}.str.replace_all({1}, {2})"), Render::Template("REGEXP_REPLACE({0}, {1}, {2}, 'g')"))) }
inventory::submit! { Function("regex_match", "Text", Doc("regex_match(text, pattern)", "True where the pattern matches somewhere in the text.", "regex_match(email, \"@example\\.com$\")"), (2, 2), Returns::Is(Type::Bool), regex_match, Code(Render::Custom(raw), Render::Template("{0}.str.contains({1})"), Render::Template("REGEXP_MATCHES({0}, {1})"))) }
inventory::submit! { Function("normalize", "Text", Doc("normalize(text)", "The text without accents, in lower case, with single spaces, to compare spellings.", "normalize(\"  Évry  Courcouronnes \")"), (1, 1), Returns::Is(Type::Text), normalize, Code(Render::Template(r#"{0}.str.normalize("NFKD").str.encode("ascii", "ignore").str.decode("ascii").str.lower().str.split().str.join(" ")"#), Render::Template(r#"{0}.str.normalize("NFKD").str.replace_all(r"\p{Mn}", "").str.to_lowercase().str.replace_all(r"\s+", " ").str.strip_chars()"#), Render::Template("LOWER(TRIM(STRIP_ACCENTS({0})))"))) }
inventory::submit! { Function("text", "Text", Doc("text(value)", "The value written as text.", "text(year(order_date))"), (1, 1), Returns::Is(Type::Text), text, Code(Render::Template("{0}.astype(str)"), Render::Template("{0}.cast(pl.Utf8)"), Render::Template("CAST({0} AS VARCHAR)"))) }
inventory::submit! { Function("number", "Text", Doc("number(text)", "The text read as a number, empty when it is not one.", "number(left(code, 3))"), (1, 1), Returns::Is(Type::Number), number, Code(Render::Template("pd.to_numeric({0}, errors=\"coerce\")"), Render::Template("{0}.cast(pl.Float64, strict=False)"), Render::Template("TRY_CAST({0} AS DOUBLE)"))) }
