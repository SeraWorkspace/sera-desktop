use super::{
    code::Code,
    parse::Expr,
    value::{Type, Value},
};

pub type Eval = for<'a> fn(&[Value<'a>]) -> Value<'a>;

pub const MANY: usize = usize::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Returns {
    Is(Type),
    First,
    Branches,
    Cases,
    Every,
}

pub struct Doc(pub &'static str, pub &'static str, pub &'static str);

pub struct Function(
    pub &'static str,
    pub &'static str,
    pub Doc,
    pub (usize, usize),
    pub Returns,
    pub Eval,
    pub Code,
);

inventory::collect!(Function);

pub struct Check(pub &'static str, pub fn(&[Expr]) -> Result<(), String>);

inventory::collect!(Check);

impl Function {
    pub fn name(&self) -> &'static str {
        self.0
    }

    pub fn group(&self) -> &'static str {
        self.1
    }

    pub fn signature(&self) -> &'static str {
        self.2 .0
    }

    pub fn summary(&self) -> &'static str {
        self.2 .1
    }

    pub fn example(&self) -> &'static str {
        self.2 .2
    }

    pub fn accepts(&self, count: usize) -> bool {
        (self.3 .0..=self.3 .1).contains(&count)
    }

    pub fn arity(&self) -> String {
        let plural = |n: usize| match n {
            1 => "1 value".to_owned(),
            n => format!("{n} values"),
        };
        match self.3 {
            (low, MANY) => format!("{} takes at least {}", self.0, plural(low)),
            (low, high) if low == high => format!("{} takes {}", self.0, plural(low)),
            (low, high) if high == low + 1 => format!("{} takes {low} or {}", self.0, plural(high)),
            (low, high) => format!("{} takes {low} to {}", self.0, plural(high)),
        }
    }

    pub fn eval<'a>(&self, args: &[Value<'a>]) -> Value<'a> {
        (self.5)(args)
    }

    pub fn returns(&self, types: &[Type]) -> Type {
        match self.4 {
            Returns::Is(kind) => kind,
            Returns::First => types.first().copied().unwrap_or(Type::Any),
            Returns::Branches => Type::common(types.iter().skip(1).copied()),
            Returns::Cases => Type::common(types.iter().enumerate().filter_map(|(at, kind)| {
                (at % 2 == 1 || at + 1 == types.len() && types.len() % 2 == 1).then_some(*kind)
            })),
            Returns::Every => Type::common(types.iter().copied()),
        }
    }

    pub fn code(&self) -> &Code {
        &self.6
    }

    pub fn check(&self, args: &[Expr]) -> Result<(), String> {
        inventory::iter::<Check>
            .into_iter()
            .filter(|check| check.0 == self.0)
            .try_for_each(|check| (check.1)(args))
    }
}

pub fn all() -> impl Iterator<Item = &'static Function> {
    inventory::iter::<Function>.into_iter()
}

pub fn find(name: &str) -> Option<&'static Function> {
    all().find(|function| function.name().eq_ignore_ascii_case(name))
}

pub fn argument<'v, 'a>(args: &'v [Value<'a>], at: usize) -> &'v Value<'a> {
    const NULL: Value<'static> = Value::Null;
    args.get(at).unwrap_or(&NULL)
}
