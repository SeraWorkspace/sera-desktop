use super::{fill, literal, Grammar};
use crate::{
    process::{self, Process},
    store::Table,
};

pub struct Phrase(pub &'static str, pub &'static str);

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Name(String),
    Text(String),
    Number(String),
    Mark(&'static str),
}

const MARKS: [&str; 26] = [
    "#{", "==", "!=", "<=", ">=", "&&", "||", "(", ")", "[", "]", "{", "}", ",", ":", ".", "|",
    "+", "-", "*", "/", "%", "<", ">", "!", "=",
];

const ALIASES: [(&str, &str); 6] = [
    ("==", "eq"),
    ("=", "eq"),
    ("!=", "ne"),
    ("<>", "ne"),
    (">=", "ge"),
    ("<=", "le"),
];

const LOGIC: [(&str, &str, u8); 2] = [("||", "|", 1), ("&&", "&", 2)];
const COMPARE: [&str; 6] = ["==", "!=", "<", "<=", ">", ">="];
const SUMS: [&str; 2] = ["+", "-"];
const PRODUCTS: [&str; 3] = ["*", "/", "%"];

fn tokens(text: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        let rest: String = chars[at..chars.len().min(at + 2)].iter().collect();
        if c.is_whitespace() {
            at += 1;
        } else if c == '"' {
            let mut value = String::new();
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                if chars[at] == '\\' && at + 1 < chars.len() {
                    at += 1;
                }
                value.push(chars[at]);
                at += 1;
            }
            (at < chars.len()).then_some(())?;
            at += 1;
            found.push(Token::Text(value));
        } else if c.is_ascii_digit() {
            let start = at;
            while at < chars.len()
                && (chars[at].is_ascii_digit() || chars[at] == '.' || chars[at] == '_')
            {
                at += 1;
            }
            let number: String = chars[start..at].iter().filter(|c| **c != '_').collect();
            found.push(Token::Number(number));
        } else if c.is_alphabetic() || c == '_' {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || chars[at] == '_') {
                at += 1;
            }
            found.push(Token::Name(chars[start..at].iter().collect()));
        } else {
            let mark = MARKS.iter().find(|mark| rest.starts_with(**mark))?;
            at += mark.chars().count();
            found.push(Token::Mark(mark));
        }
    }
    Some(found)
}

#[derive(Clone, Debug, PartialEq)]
enum Arg {
    Text(String),
    Number(String),
    Flag(bool),
    List(Vec<Arg>),
    Map(Vec<(String, Arg)>),
    Closure(String, Vec<Token>),
}

struct Reader(Vec<Token>, usize);

impl Reader {
    fn peek(&self) -> Option<&Token> {
        self.0.get(self.1)
    }

    fn next(&mut self) -> Option<Token> {
        let token = self.0.get(self.1).cloned();
        self.1 += 1;
        token
    }

    fn mark(&mut self, wanted: &str) -> Option<()> {
        match self.next()? {
            Token::Mark(mark) if mark == wanted => Some(()),
            _ => None,
        }
    }

    fn at(&self, wanted: &str) -> bool {
        matches!(self.peek(), Some(Token::Mark(mark)) if *mark == wanted)
    }

    fn name(&mut self) -> Option<String> {
        match self.next()? {
            Token::Name(name) => Some(name),
            _ => None,
        }
    }

    fn done(&self) -> bool {
        self.1 >= self.0.len()
    }

    fn arg(&mut self) -> Option<Arg> {
        match self.next()? {
            Token::Text(text) => Some(Arg::Text(text)),
            Token::Number(number) => Some(Arg::Number(number)),
            Token::Mark("-") => match self.next()? {
                Token::Number(number) => Some(Arg::Number(format!("-{number}"))),
                _ => None,
            },
            Token::Name(name) if name == "true" || name == "false" => {
                Some(Arg::Flag(name == "true"))
            }
            Token::Mark("[") => self.list("]").map(Arg::List),
            Token::Mark("#{") => self.map().map(Arg::Map),
            Token::Mark("|") => self.closure(),
            _ => None,
        }
    }

    fn list(&mut self, end: &str) -> Option<Vec<Arg>> {
        let mut items = Vec::new();
        while !self.at(end) {
            items.push(self.arg()?);
            if !self.at(end) {
                self.mark(",")?;
            }
        }
        self.mark(end)?;
        Some(items)
    }

    fn map(&mut self) -> Option<Vec<(String, Arg)>> {
        let mut pairs = Vec::new();
        while !self.at("}") {
            let key = match self.next()? {
                Token::Name(name) | Token::Text(name) => name,
                _ => return None,
            };
            self.mark(":")?;
            pairs.push((key, self.arg()?));
            if !self.at("}") {
                self.mark(",")?;
            }
        }
        self.mark("}")?;
        Some(pairs)
    }

    fn closure(&mut self) -> Option<Arg> {
        let param = self.name()?;
        self.mark("|")?;
        let mut depth = 0usize;
        let mut body = Vec::new();
        while let Some(token) = self.peek() {
            match token {
                Token::Mark("(") | Token::Mark("[") => depth += 1,
                Token::Mark(")") | Token::Mark("]") if depth == 0 => break,
                Token::Mark(",") if depth == 0 => break,
                Token::Mark(")") | Token::Mark("]") => depth -= 1,
                _ => {}
            }
            body.push(self.next()?);
        }
        (!body.is_empty()).then_some(Arg::Closure(param, body))
    }
}

struct Call(String, Vec<Arg>);

fn call(statement: &str) -> Option<Call> {
    let mut reader = Reader(tokens(statement)?, 0);
    (reader.name()? == "table").then_some(())?;
    reader.mark(".")?;
    let verb = reader.name()?;
    let args = match reader.at("(") {
        true => {
            reader.mark("(")?;
            reader.list(")")?
        }
        false => Vec::new(),
    };
    reader.done().then_some(Call(verb, args))
}

pub fn statements(code: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut current = String::new();
    let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
    let mut lines = code.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        if !quoted && depth == 0 && trimmed.starts_with("//") {
            continue;
        }
        for c in line.chars().chain(lines.peek().map(|_| '\n')) {
            match (quoted, c) {
                (true, '\\') if !escaped => escaped = true,
                (true, '"') if !escaped => quoted = false,
                (true, _) => escaped = false,
                (false, '"') => quoted = true,
                (false, '(' | '[' | '{') => depth += 1,
                (false, ')' | ']' | '}') => depth -= 1,
                _ => {}
            }
            match (quoted, depth, c) {
                (false, 0, ';') => {
                    found.push(current.trim().to_owned());
                    current.clear();
                }
                _ => current.push(c),
            }
        }
    }
    found.push(current.trim().to_owned());
    found.retain(|statement| !statement.is_empty());
    found
}

fn operator(symbol: &str) -> Option<&'static str> {
    let id = ALIASES
        .iter()
        .find(|(alias, _)| *alias == symbol)
        .map_or(symbol, |(_, id)| id);
    process::operator(id)
        .or_else(|| process::operators().find(|o| o.label() == id))
        .map(|o| o.id())
}

fn names(arg: &Arg) -> Option<Vec<String>> {
    match arg {
        Arg::Text(name) => Some(vec![literal(name)]),
        Arg::List(items) => items
            .iter()
            .map(|item| match item {
                Arg::Text(name) => Some(literal(name)),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

fn list(items: Vec<String>) -> String {
    format!("[{}]", items.join(", "))
}

fn value(arg: &Arg) -> Option<String> {
    match arg {
        Arg::Text(text) => Some(literal(text)),
        Arg::Number(number) => Some(number.clone()),
        Arg::Flag(flag) => Some(if *flag { "True" } else { "False" }.to_owned()),
        Arg::List(items) => items
            .iter()
            .map(value)
            .collect::<Option<Vec<_>>>()
            .map(list),
        _ => None,
    }
}

fn needle(arg: Option<&Arg>) -> Option<String> {
    match arg {
        None => Some(String::new()),
        Some(Arg::Text(text)) => Some(text.clone()),
        Some(Arg::Number(number)) => Some(number.clone()),
        Some(Arg::List(items)) => items
            .iter()
            .map(|item| needle(Some(item)))
            .collect::<Option<Vec<_>>>()
            .map(|items| items.join(", ")),
        _ => None,
    }
}

struct Expression<'a> {
    grammar: &'a Grammar,
    param: &'a str,
    target: Option<&'a str>,
    reader: Reader,
}

impl Expression<'_> {
    fn parse(&mut self, floor: u8) -> Option<String> {
        let mut left = self.unary()?;
        while let Some(Token::Mark(mark)) = self.reader.peek().cloned() {
            let (python, level) = match LOGIC.iter().find(|(rhai, _, _)| *rhai == mark) {
                Some((_, python, level)) => (*python, *level),
                None if COMPARE.contains(&mark) => (mark, 3),
                None if SUMS.contains(&mark) => (mark, 4),
                None if PRODUCTS.contains(&mark) => (mark, 5),
                None => break,
            };
            if level <= floor {
                break;
            }
            self.reader.next();
            let right = self.parse(level)?;
            left = format!("({left} {python} {right})");
        }
        Some(left)
    }

    fn unary(&mut self) -> Option<String> {
        match self.reader.peek()? {
            Token::Mark("!") => {
                self.reader.next();
                Some(format!("~{}", self.unary()?))
            }
            Token::Mark("-") => {
                self.reader.next();
                Some(format!("-{}", self.unary()?))
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Option<String> {
        match self.reader.next()? {
            Token::Number(number) => Some(number),
            Token::Text(text) => Some(literal(&text)),
            Token::Name(name) if name == "true" || name == "false" => {
                Some(if name == "true" { "True" } else { "False" }.to_owned())
            }
            Token::Name(name) if name == self.param => self.field(),
            Token::Mark("(") => {
                let inner = self.parse(0)?;
                self.reader.mark(")")?;
                Some(inner)
            }
            _ => None,
        }
    }

    fn field(&mut self) -> Option<String> {
        let column = match (self.reader.peek(), self.target) {
            (Some(Token::Mark(".")), _) => {
                self.reader.next();
                self.reader.name()?
            }
            (Some(Token::Mark("[")), _) => {
                self.reader.next();
                let Token::Text(name) = self.reader.next()? else {
                    return None;
                };
                self.reader.mark("]")?;
                name
            }
            (_, Some(target)) => target.to_owned(),
            _ => return None,
        };
        Some(fill(self.grammar.field, &[("name", &literal(&column))]))
    }
}

impl Grammar {
    pub(super) fn phrase(&self, key: &str) -> Option<&'static str> {
        self.phrases.iter().find(|p| p.0 == key).map(|p| p.1)
    }

    fn said(&self, key: &str, pairs: &[(&str, &str)]) -> Option<Vec<String>> {
        self.phrase(key).map(|template| vec![fill(template, pairs)])
    }

    fn sorted(&self, name: &str, descending: bool) -> Option<Vec<String>> {
        let flag = |on: bool| if on { "True" } else { "False" };
        self.said(
            "sort",
            &[
                ("name", name),
                ("ascending", flag(!descending)),
                ("descending", flag(descending)),
            ],
        )
    }

    fn expression(&self, param: &str, body: &[Token], target: Option<&str>) -> Option<String> {
        let mut expression = Expression {
            grammar: self,
            param,
            target,
            reader: Reader(body.to_vec(), 0),
        };
        let text = expression.parse(0)?;
        expression.reader.done().then_some(text)
    }

    fn rows(&self, table: &Table, verb: &str, args: &[Arg]) -> Option<Vec<String>> {
        let (Some(Arg::Text(column)), Some(Arg::Text(symbol))) = (args.first(), args.get(1)) else {
            return None;
        };
        let process = Process {
            action: verb.to_owned(),
            enabled: true,
            column: column.clone(),
            operator: operator(symbol)?.to_owned(),
            value: needle(args.get(2))?,
            ..Process::default()
        };
        self.row(table, &process)
            .map(|test| vec![self.start.to_owned(), test, self.filter.to_owned()])
    }

    fn translate(&self, table: &Table, call: &Call) -> Option<Vec<String>> {
        let Call(verb, args) = call;
        let text = |at: usize| match args.get(at) {
            Some(Arg::Text(text)) => Some(literal(text)),
            _ => None,
        };
        match (verb.as_str(), args.as_slice()) {
            ("rows" | "columns" | "save" | "export" | "print", _) => Some(Vec::new()),
            ("rename", [Arg::Map(pairs)]) => {
                let pairs: Option<Vec<String>> = pairs
                    .iter()
                    .map(|(from, to)| match to {
                        Arg::Text(to) => Some(format!("{}: {}", literal(from), literal(to))),
                        _ => None,
                    })
                    .collect();
                self.said("rename", &[("pairs", &pairs?.join(", "))])
            }
            ("rename", [Arg::Text(from), Arg::Text(to)]) => self.said(
                "rename",
                &[("pairs", &format!("{}: {}", literal(from), literal(to)))],
            ),
            ("drop", [names_of]) => self.said("drop", &[("names", &list(names(names_of)?))]),
            ("keep", [names_of]) => self.said("keep", &[("names", &list(names(names_of)?))]),
            ("filter", [Arg::Closure(param, body)]) => {
                self.said("filter", &[("test", &self.expression(param, body, None)?)])
            }
            ("keep_where" | "drop_where", _) => self.rows(table, verb, args),
            ("map", [Arg::Text(column), Arg::Closure(param, body)]) => self.said(
                "derive",
                &[
                    ("name", &literal(column)),
                    ("expr", &self.expression(param, body, Some(column))?),
                ],
            ),
            ("add", [Arg::Text(column), Arg::Closure(param, body)]) => self.said(
                "derive",
                &[
                    ("name", &literal(column)),
                    ("expr", &self.expression(param, body, None)?),
                ],
            ),
            ("set", [Arg::Text(column), Arg::List(_)]) => self.said(
                "set_list",
                &[("name", &literal(column)), ("value", &value(&args[1])?)],
            ),
            ("set", [Arg::Text(column), other]) => self.said(
                "set",
                &[("name", &literal(column)), ("value", &value(other)?)],
            ),
            ("fill", [Arg::Text(column), other]) => self.said(
                "fill",
                &[("name", &literal(column)), ("value", &value(other)?)],
            ),
            ("trim", []) => self.said("trim_all", &[]),
            ("trim" | "lower" | "upper", [Arg::Text(_)]) => self.said(verb, &[("name", &text(0)?)]),
            ("replace", [Arg::Text(_), Arg::Text(_), Arg::Text(_)]) => self.said(
                "replace",
                &[("name", &text(0)?), ("from", &text(1)?), ("to", &text(2)?)],
            ),
            ("cast", [Arg::Text(column), Arg::Text(kind)]) => self
                .casts
                .iter()
                .find(|cast| cast.0 == kind)
                .map(|cast| vec![fill(cast.1, &[("name", &literal(column))])]),
            ("sort", [Arg::Text(_)]) => self.sorted(&text(0)?, false),
            ("sort", [Arg::Text(_), Arg::Text(order)]) => self.sorted(&text(0)?, order == "desc"),
            ("dedupe", []) => self.said("dedupe", &[]),
            ("dedupe", [names_of]) => self.said("dedupe_on", &[("names", &list(names(names_of)?))]),
            ("drop_empty", []) => self.said("drop_empty", &[]),
            ("drop_empty", [Arg::Text(_)]) => self.said("drop_empty_on", &[("name", &text(0)?)]),
            ("head", [Arg::Number(n)]) => self.said("head", &[("n", n)]),
            _ => None,
        }
    }

    pub fn script(&self, table: &Table, code: &str) -> (Vec<String>, usize) {
        statements(code).iter().fold(
            (Vec::new(), 0),
            |(mut lines, missed), statement| match call(statement)
                .and_then(|found| self.translate(table, &found))
            {
                Some(found) => {
                    lines.extend(found);
                    (lines, missed)
                }
                None => {
                    lines.extend(
                        statement
                            .lines()
                            .map(|line| format!("# {}", line.trim_end())),
                    );
                    (lines, missed + 1)
                }
            },
        )
    }
}

pub fn rename(code: &str, from: &str, to: &str) -> String {
    let chars: Vec<char> = code.chars().collect();
    let wanted: Vec<char> = from.chars().collect();
    let mut out = String::with_capacity(code.len());
    let (mut at, mut quoted, mut comment) = (0, false, false);
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
    while at < chars.len() {
        let c = chars[at];
        match (quoted, comment, c) {
            (_, true, '\n') => comment = false,
            (false, false, '#') => comment = true,
            (true, _, '\\') => {
                out.push(c);
                at += 1;
                out.extend(chars.get(at));
                at += 1;
                continue;
            }
            (false, false, '"') | (true, _, '"') => quoted = !quoted,
            _ => {}
        }
        let here = !quoted
            && !comment
            && chars[at..].starts_with(&wanted)
            && !word(at.checked_sub(1).and_then(|before| chars.get(before)))
            && !word(chars.get(at + wanted.len()));
        match here {
            true => {
                out.push_str(to);
                at += wanted.len();
            }
            false => {
                out.push(c);
                at += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{code::find, store::TableBuilder};

    fn table() -> Table {
        let mut builder = TableBuilder::new(["region", "Revenue", "Units", "channel"]);
        builder.push_row(["North", "3", "1", "Web"]);
        builder.finish()
    }

    fn lines(dialect: &str, code: &str) -> (Vec<String>, usize) {
        find(dialect).unwrap().grammar().script(&table(), code)
    }

    #[test]
    fn splits_statements_outside_strings_and_blocks() {
        let found = statements("// tidy\ntable.lower(\"a;b\");\ntable.add(\"x\", |row| { row.a; row.b });\n\ntable.head(3)");
        assert_eq!(found.len(), 3);
        assert_eq!(found[0], "table.lower(\"a;b\")");
        assert!(found[1].contains("row.a; row.b"));
    }

    #[test]
    fn translates_the_common_verbs_to_pandas() {
        let code = r#"table.rename(#{ revenue: "Revenue", units: "Units" });
table.lower("channel");
table.add("price", |row| row.Revenue / row.Units);
table.keep_where("Revenue", ">", 40000);
table.filter(|row| row.Units > 2 && !(row["channel"] == "web"));
table.map("Revenue", |v| v * 1.08);
table.sort("Revenue", "desc");
table.drop(["Units"]);
table.save("big.csv");"#;
        let (pandas, missed) = lines("pandas", code);
        assert_eq!(missed, 0);
        assert_eq!(
            pandas[0],
            r#"df = df.rename(columns={"revenue": "Revenue", "units": "Units"})"#
        );
        assert_eq!(pandas[1], r#"df["channel"] = df["channel"].str.lower()"#);
        assert_eq!(pandas[2], r#"df["price"] = (df["Revenue"] / df["Units"])"#);
        assert_eq!(pandas[3], "keep = pd.Series(True, index=df.index)");
        assert_eq!(
            pandas[4],
            r#"keep &= (df["Revenue"] > 40000.0).fillna(False)"#
        );
        assert_eq!(pandas[5], "df = df[keep]");
        assert_eq!(
            pandas[6],
            r#"df = df[((df["Units"] > 2) & ~(df["channel"] == "web"))]"#
        );
        assert_eq!(pandas[7], r#"df["Revenue"] = (df["Revenue"] * 1.08)"#);
        assert_eq!(
            pandas[8],
            r#"df = df.sort_values("Revenue", ascending=False)"#
        );
        assert_eq!(pandas[9], r#"df = df.drop(columns=["Units"])"#);
        assert_eq!(pandas.len(), 10);
    }

    #[test]
    fn translates_to_polars_and_keeps_what_it_cannot_read_as_comments() {
        let (polars, missed) = lines(
            "polars",
            "table.add(\"price\", |row| row.Revenue / row.Units);\nlet total = table.rows;\ntable.head(10);",
        );
        assert_eq!(missed, 1);
        assert_eq!(
            polars[0],
            r#"df = df.with_columns((pl.col("Revenue") / pl.col("Units")).alias("price"))"#
        );
        assert_eq!(polars[1], "# let total = table.rows");
        assert_eq!(polars[2], "df = df.head(10)");
    }

    #[test]
    fn renames_the_frame_outside_strings_and_comments() {
        let code = "df = pd.read_csv(\"df.csv\")\nkeep = pd.Series(True, index=df.index)\n# df stays\ndf2 = df[keep]";
        assert_eq!(
            rename(code, "df", "sales"),
            "sales = pd.read_csv(\"df.csv\")\nkeep = pd.Series(True, index=sales.index)\n# df stays\ndf2 = sales[keep]"
        );
    }
}
