use super::{
    code::{Arg, Code, Language, Render},
    function::{argument, Doc, Function, Returns, MANY},
    operator::compare,
    value::{finite, Type, Value},
};

fn unary<'a>(args: &[Value<'a>], op: fn(f64) -> f64) -> Value<'a> {
    finite(argument(args, 0).number().map(op))
}

fn absolute<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::abs)
}

fn rounded<'a>(args: &[Value<'a>]) -> Value<'a> {
    let digits = match args.get(1) {
        None => Some(0.0),
        Some(value) => value.number(),
    };
    match (argument(args, 0).number(), digits) {
        (Some(n), Some(digits)) => {
            let scale = 10f64.powi(digits.round() as i32);
            finite(Some((n * scale).round() / scale))
        }
        _ => Value::Null,
    }
}

fn floor<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::floor)
}

fn ceil<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::ceil)
}

fn root<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::sqrt)
}

fn power<'a>(args: &[Value<'a>]) -> Value<'a> {
    match (argument(args, 0).number(), argument(args, 1).number()) {
        (Some(base), Some(exponent)) => finite(Some(base.powf(exponent))),
        _ => Value::Null,
    }
}

fn logarithm<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::ln)
}

fn exponential<'a>(args: &[Value<'a>]) -> Value<'a> {
    unary(args, f64::exp)
}

fn extreme<'a>(args: &[Value<'a>], keep: std::cmp::Ordering) -> Value<'a> {
    args.iter()
        .filter(|value| !value.is_null())
        .fold(None::<&Value<'a>>, |best, value| match best {
            Some(best) if compare(value, best) != Some(keep) => Some(best),
            _ => Some(value),
        })
        .cloned()
        .unwrap_or(Value::Null)
}

fn smallest<'a>(args: &[Value<'a>]) -> Value<'a> {
    extreme(args, std::cmp::Ordering::Less)
}

fn largest<'a>(args: &[Value<'a>]) -> Value<'a> {
    extreme(args, std::cmp::Ordering::Greater)
}

fn folded(args: &[Arg], function: &str) -> String {
    args[1..].iter().fold(args[0].code.clone(), |code, arg| {
        format!("{function}({code}, {})", arg.code)
    })
}

fn minimum(language: Language, args: &[Arg]) -> String {
    match language {
        Language::Pandas => folded(args, "np.minimum"),
        Language::Polars => format!("pl.min_horizontal({})", super::code::joined(args)),
        Language::Sql => format!("LEAST({})", super::code::joined(args)),
    }
}

fn maximum(language: Language, args: &[Arg]) -> String {
    match language {
        Language::Pandas => folded(args, "np.maximum"),
        Language::Polars => format!("pl.max_horizontal({})", super::code::joined(args)),
        Language::Sql => format!("GREATEST({})", super::code::joined(args)),
    }
}

inventory::submit! { Function("abs", "Numbers", Doc("abs(number)", "The number without its sign.", "abs(revenue - target)"), (1, 1), Returns::Is(Type::Number), absolute, Code(Render::Template("{0}.abs()"), Render::Template("{0}.abs()"), Render::Template("ABS({0})"))) }
inventory::submit! { Function("round", "Numbers", Doc("round(number, digits)", "The number rounded to the given number of decimals, none by default.", "round(revenue / orders, 2)"), (1, 2), Returns::Is(Type::Number), rounded, Code(Render::Template("{0}.round({1|0})"), Render::Template("{0}.round({1|0})"), Render::Template("ROUND({0}, {1|0})"))) }
inventory::submit! { Function("floor", "Numbers", Doc("floor(number)", "The largest whole number not above it.", "floor(age / 10) * 10"), (1, 1), Returns::Is(Type::Number), floor, Code(Render::Template("np.floor({0})"), Render::Template("{0}.floor()"), Render::Template("FLOOR({0})"))) }
inventory::submit! { Function("ceil", "Numbers", Doc("ceil(number)", "The smallest whole number not below it.", "ceil(units / 12)"), (1, 1), Returns::Is(Type::Number), ceil, Code(Render::Template("np.ceil({0})"), Render::Template("{0}.ceil()"), Render::Template("CEIL({0})"))) }
inventory::submit! { Function("sqrt", "Numbers", Doc("sqrt(number)", "The square root.", "sqrt(variance)"), (1, 1), Returns::Is(Type::Number), root, Code(Render::Template("np.sqrt({0})"), Render::Template("{0}.sqrt()"), Render::Template("SQRT({0})"))) }
inventory::submit! { Function("power", "Numbers", Doc("power(number, exponent)", "The number raised to the exponent, like number ^ exponent.", "power(1 + rate, years)"), (2, 2), Returns::Is(Type::Number), power, Code(Render::Template("({0} ** {1})"), Render::Template("({0} ** {1})"), Render::Template("POWER({0}, {1})"))) }
inventory::submit! { Function("ln", "Numbers", Doc("ln(number)", "The natural logarithm.", "ln(revenue)"), (1, 1), Returns::Is(Type::Number), logarithm, Code(Render::Template("np.log({0})"), Render::Template("{0}.log()"), Render::Template("LN({0})"))) }
inventory::submit! { Function("exp", "Numbers", Doc("exp(number)", "e raised to the number.", "exp(score)"), (1, 1), Returns::Is(Type::Number), exponential, Code(Render::Template("np.exp({0})"), Render::Template("{0}.exp()"), Render::Template("EXP({0})"))) }
inventory::submit! { Function("min", "Numbers", Doc("min(value, …)", "The smallest of the values on the row, empty ones left out.", "min(price, list_price)"), (1, MANY), Returns::Every, smallest, Code(Render::Custom(minimum), Render::Custom(minimum), Render::Custom(minimum))) }
inventory::submit! { Function("max", "Numbers", Doc("max(value, …)", "The largest of the values on the row, empty ones left out.", "max(0, revenue - cost)"), (1, MANY), Returns::Every, largest, Code(Render::Custom(maximum), Render::Custom(maximum), Render::Custom(maximum))) }
