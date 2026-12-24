use super::value::spell;
use crate::code::literal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Pandas,
    Polars,
    Sql,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Literal {
    Number(f64),
    Text(String),
}

pub struct Arg {
    pub code: String,
    pub literal: Option<Literal>,
}

pub type Custom = fn(Language, &[Arg]) -> String;

pub enum Render {
    Template(&'static str),
    Custom(Custom),
}

pub struct Code(pub Render, pub Render, pub Render);

impl Language {
    pub const ALL: [Language; 3] = [Language::Pandas, Language::Polars, Language::Sql];

    pub fn id(self) -> &'static str {
        match self {
            Language::Pandas => "pandas",
            Language::Polars => "polars",
            Language::Sql => "sql",
        }
    }

    pub fn find(id: &str) -> Option<Language> {
        Language::ALL
            .into_iter()
            .find(|language| language.id() == id)
    }

    pub fn column(self, name: &str) -> String {
        match self {
            Language::Pandas => format!("df[{}]", literal(name)),
            Language::Polars => format!("pl.col({})", literal(name)),
            Language::Sql => format!("\"{}\"", name.replace('"', "\"\"")),
        }
    }

    pub fn text(self, text: &str) -> String {
        match self {
            Language::Pandas => literal(text),
            Language::Polars => format!("pl.lit({})", literal(text)),
            Language::Sql => format!("'{}'", text.replace('\'', "''")),
        }
    }

    pub fn truth(self, flag: bool) -> String {
        match (self, flag) {
            (Language::Pandas, true) => "True".into(),
            (Language::Pandas, false) => "False".into(),
            (Language::Polars, true) => "pl.lit(True)".into(),
            (Language::Polars, false) => "pl.lit(False)".into(),
            (Language::Sql, true) => "TRUE".into(),
            (Language::Sql, false) => "FALSE".into(),
        }
    }

    pub fn null(self) -> &'static str {
        match self {
            Language::Pandas => "None",
            Language::Polars => "pl.lit(None)",
            Language::Sql => "NULL",
        }
    }
}

impl Arg {
    pub fn raw(&self) -> Option<&str> {
        match &self.literal {
            Some(Literal::Text(text)) => Some(text),
            _ => None,
        }
    }

    pub fn amount(&self) -> Option<f64> {
        match &self.literal {
            Some(Literal::Number(n)) => Some(*n),
            _ => None,
        }
    }

    pub fn python(&self) -> String {
        match &self.literal {
            Some(Literal::Text(text)) => literal(text),
            Some(Literal::Number(n)) => spell(*n),
            None => self.code.clone(),
        }
    }
}

impl Code {
    pub fn render(&self, language: Language, args: &[Arg]) -> String {
        let render = match language {
            Language::Pandas => &self.0,
            Language::Polars => &self.1,
            Language::Sql => &self.2,
        };
        match render {
            Render::Template(template) => fill(template, args),
            Render::Custom(custom) => custom(language, args),
        }
    }
}

pub fn joined(args: &[Arg]) -> String {
    args.iter()
        .map(|arg| arg.code.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn fill(template: &str, args: &[Arg]) -> String {
    let chars: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() {
        let close = chars[at..].iter().position(|c| *c == '}').map(|p| at + p);
        let inner: Option<String> = match (chars[at], close) {
            ('{', Some(end)) => Some(chars[at + 1..end].iter().collect()),
            _ => None,
        };
        let placeholder = inner.as_deref().and_then(|inner| {
            let (head, default) = inner.split_once('|').unwrap_or((inner, ""));
            let (digits, rest) = head
                .strip_suffix('*')
                .map_or((head, false), |digits| (digits, true));
            let index = match digits {
                "" if rest => 0,
                text => text.parse::<usize>().ok()?,
            };
            Some(match rest {
                true => joined(args.get(index..).unwrap_or_default()),
                false => args
                    .get(index)
                    .map_or(default.to_owned(), |arg| arg.code.clone()),
            })
        });
        match (placeholder, close) {
            (Some(text), Some(end)) => {
                out.push_str(&text);
                at = end + 1;
            }
            _ => {
                out.push(chars[at]);
                at += 1;
            }
        }
    }
    out
}
