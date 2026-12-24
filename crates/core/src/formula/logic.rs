use std::cmp::Ordering;

use super::{
    code::{joined, Arg, Code, Language, Render},
    function::{argument, Doc, Function, Returns, MANY},
    operator::compare,
    value::{Type, Value},
};

fn when<'a>(args: &[Value<'a>]) -> Value<'a> {
    match argument(args, 0).truth() {
        Some(true) => argument(args, 1).clone(),
        _ => argument(args, 2).clone(),
    }
}

fn case<'a>(args: &[Value<'a>]) -> Value<'a> {
    let pairs = args.len() / 2;
    (0..pairs)
        .find(|pair| args[pair * 2].truth() == Some(true))
        .map(|pair| args[pair * 2 + 1].clone())
        .unwrap_or_else(|| match args.len() % 2 {
            1 => args[args.len() - 1].clone(),
            _ => Value::Null,
        })
}

fn coalesce<'a>(args: &[Value<'a>]) -> Value<'a> {
    args.iter()
        .find(|value| !value.is_null())
        .cloned()
        .unwrap_or(Value::Null)
}

fn empty<'a>(args: &[Value<'a>]) -> Value<'a> {
    Value::Bool(match argument(args, 0) {
        Value::Null => true,
        Value::Text(text) => text.trim().is_empty(),
        _ => false,
    })
}

fn between<'a>(args: &[Value<'a>]) -> Value<'a> {
    let value = argument(args, 0);
    match (
        compare(value, argument(args, 1)),
        compare(value, argument(args, 2)),
    ) {
        (Some(low), Some(high)) => Value::Bool(low != Ordering::Less && high != Ordering::Greater),
        _ => Value::Null,
    }
}

fn one_of<'a>(args: &[Value<'a>]) -> Value<'a> {
    match argument(args, 0) {
        Value::Null => Value::Null,
        value => Value::Bool(
            args[1..]
                .iter()
                .any(|other| compare(value, other) == Some(Ordering::Equal)),
        ),
    }
}

fn cases(language: Language, args: &[Arg]) -> String {
    let pairs: Vec<(&Arg, &Arg)> = args
        .chunks(2)
        .filter(|c| c.len() == 2)
        .map(|c| (&c[0], &c[1]))
        .collect();
    let fallback = (args.len() % 2 == 1).then(|| args[args.len() - 1].code.clone());
    match language {
        Language::Pandas => format!(
            "np.select([{}], [{}], {})",
            pairs
                .iter()
                .map(|(c, _)| c.code.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            pairs
                .iter()
                .map(|(_, v)| v.code.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            fallback.unwrap_or_else(|| "None".into())
        ),
        Language::Polars => {
            let chain: String = pairs
                .iter()
                .enumerate()
                .map(|(at, (c, v))| match at {
                    0 => format!("pl.when({}).then({})", c.code, v.code),
                    _ => format!(".when({}).then({})", c.code, v.code),
                })
                .collect();
            format!(
                "{chain}.otherwise({})",
                fallback.unwrap_or_else(|| "pl.lit(None)".into())
            )
        }
        Language::Sql => format!(
            "CASE {} ELSE {} END",
            pairs
                .iter()
                .map(|(c, v)| format!("WHEN {} THEN {}", c.code, v.code))
                .collect::<Vec<_>>()
                .join(" "),
            fallback.unwrap_or_else(|| "NULL".into())
        ),
    }
}

fn filled(_: Language, args: &[Arg]) -> String {
    args[1..].iter().fold(args[0].code.clone(), |code, arg| {
        format!("{code}.fillna({})", arg.code)
    })
}

fn listed(language: Language, args: &[Arg]) -> String {
    let items = args[1..]
        .iter()
        .map(Arg::python)
        .collect::<Vec<_>>()
        .join(", ");
    match language {
        Language::Pandas => format!("{}.isin([{items}])", args[0].code),
        Language::Polars => format!("{}.is_in([{items}])", args[0].code),
        Language::Sql => format!("({} IN ({}))", args[0].code, joined(&args[1..])),
    }
}

inventory::submit! { Function("if", "Logic", Doc("if(condition, then, otherwise)", "The second value where the condition holds, the third one elsewhere.", "if(margin > 0, \"profit\", \"loss\")"), (2, 3), Returns::Branches, when, Code(Render::Template("np.where({0}, {1}, {2|None})"), Render::Template("pl.when({0}).then({1}).otherwise({2|pl.lit(None)})"), Render::Template("CASE WHEN {0} THEN {1} ELSE {2|NULL} END"))) }
inventory::submit! { Function("case", "Logic", Doc("case(condition, value, …, otherwise)", "The value of the first condition that holds, the last value when none does.", "case(revenue > 5000, \"large\", revenue > 1000, \"medium\", \"small\")"), (2, MANY), Returns::Cases, case, Code(Render::Custom(cases), Render::Custom(cases), Render::Custom(cases))) }
inventory::submit! { Function("coalesce", "Logic", Doc("coalesce(value, …)", "The first value that is not empty.", "coalesce(discount, 0)"), (1, MANY), Returns::Every, coalesce, Code(Render::Custom(filled), Render::Template("pl.coalesce([{*}])"), Render::Template("COALESCE({*})"))) }
inventory::submit! { Function("is_empty", "Logic", Doc("is_empty(value)", "True where the cell is empty or only spaces.", "is_empty(email)"), (1, 1), Returns::Is(Type::Bool), empty, Code(Render::Template("{0}.isna()"), Render::Template("{0}.is_null()"), Render::Template("({0} IS NULL)"))) }
inventory::submit! { Function("between", "Logic", Doc("between(value, low, high)", "True where the value lies between the two bounds, both included.", "between(order_date, date(2025, 1, 1), date(2025, 3, 31))"), (3, 3), Returns::Is(Type::Bool), between, Code(Render::Template("{0}.between({1}, {2})"), Render::Template("{0}.is_between({1}, {2})"), Render::Template("({0} BETWEEN {1} AND {2})"))) }
inventory::submit! { Function("one_of", "Logic", Doc("one_of(value, choice, …)", "True where the value equals one of the choices.", "one_of(region, \"North\", \"East\")"), (2, MANY), Returns::Is(Type::Bool), one_of, Code(Render::Custom(listed), Render::Custom(listed), Render::Custom(listed))) }
