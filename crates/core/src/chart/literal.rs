use std::fmt;

use serde_json::{Map, Number, Value};

const WORDS: [(&str, Value); 5] = [
    ("True", Value::Bool(true)),
    ("False", Value::Bool(false)),
    ("None", Value::Null),
    ("Ellipsis", Value::Null),
    ("...", Value::Null),
];

const ESCAPES: [(char, char); 7] = [
    ('n', '\n'),
    ('t', '\t'),
    ('r', '\r'),
    ('0', '\0'),
    ('\\', '\\'),
    ('\'', '\''),
    ('"', '"'),
];

const CLOSERS: [(char, char); 3] = [('[', ']'), ('(', ')'), ('{', '}')];

const SKIPPED: [&str; 2] = ["import ", "from "];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralError(pub String);

impl fmt::Display for LiteralError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LiteralError {}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Call {
    pub name: String,
    pub args: Vec<Value>,
    pub kwargs: Map<String, Value>,
}

pub struct Reader<'a> {
    text: &'a str,
    at: usize,
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn closer(open: char) -> Option<char> {
    CLOSERS
        .iter()
        .find(|(o, _)| *o == open)
        .map(|(_, close)| *close)
}

impl<'a> Reader<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, at: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let next = self.peek()?;
        self.at += next.len_utf8();
        Some(next)
    }

    fn skip(&mut self) -> &mut Self {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
        self
    }

    fn fail<T>(&self, what: &str) -> Result<T, LiteralError> {
        let near: String = self.rest().chars().take(24).collect();
        Err(LiteralError(format!(
            "expected {what} at {}: {near}",
            self.at
        )))
    }

    fn eat(&mut self, expected: char) -> Result<(), LiteralError> {
        match self.skip().peek() == Some(expected) {
            true => {
                self.bump();
                Ok(())
            }
            false => self.fail(&expected.to_string()),
        }
    }

    fn word(&mut self) -> &'a str {
        let start = self.at;
        while self.peek().is_some_and(identifier) {
            self.bump();
        }
        &self.text[start..self.at]
    }

    fn quoted(&mut self) -> Result<Value, LiteralError> {
        let quote = self.bump().unwrap_or('"');
        let mut out = String::new();
        loop {
            match self.bump() {
                None => return self.fail(&quote.to_string()),
                Some(c) if c == quote => return Ok(Value::String(out)),
                Some('\\') => {
                    let escaped = self.bump().unwrap_or('\\');
                    out.push(
                        ESCAPES
                            .iter()
                            .find(|(code, _)| *code == escaped)
                            .map_or(escaped, |(_, real)| *real),
                    );
                }
                Some(c) => out.push(c),
            }
        }
    }

    fn number(&mut self) -> Result<Value, LiteralError> {
        let start = self.at;
        if matches!(self.peek(), Some('-' | '+')) {
            self.bump();
        }
        while self
            .peek()
            .is_some_and(|c| c.is_ascii_digit() || matches!(c, '.' | '_'))
        {
            self.bump();
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.bump();
            if matches!(self.peek(), Some('-' | '+')) {
                self.bump();
            }
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
            }
        }
        let text = self.text[start..self.at].replace('_', "");
        let integer = text.parse::<i64>().ok().map(Number::from);
        let float = || text.parse::<f64>().ok().and_then(Number::from_f64);
        match integer.or_else(float) {
            Some(number) => Ok(Value::Number(number)),
            None => {
                self.at = start;
                self.fail("a number")
            }
        }
    }

    fn items(&mut self, close: char) -> Result<Vec<Value>, LiteralError> {
        self.bump();
        let mut out = Vec::new();
        while self.skip().peek() != Some(close) {
            out.push(self.value()?);
            match self.skip().peek() {
                Some(',') => {
                    self.bump();
                }
                Some(c) if c == close => {}
                _ => return self.fail(&format!(", or {close}")),
            }
        }
        self.bump();
        Ok(out)
    }

    fn record(&mut self) -> Result<Value, LiteralError> {
        self.bump();
        let mut out = Map::new();
        while self.skip().peek() != Some('}') {
            let key = match self.value()? {
                Value::String(text) => text,
                other => other.to_string(),
            };
            self.eat(':')?;
            out.insert(key, self.value()?);
            match self.skip().peek() {
                Some(',') => {
                    self.bump();
                }
                Some('}') => {}
                _ => return self.fail(", or }"),
            }
        }
        self.bump();
        Ok(Value::Object(out))
    }

    pub fn value(&mut self) -> Result<Value, LiteralError> {
        match self.skip().peek() {
            Some('"' | '\'') => self.quoted(),
            Some('{') => self.record(),
            Some(open @ ('[' | '(')) => self.items(closer(open).unwrap_or(']')).map(Value::Array),
            Some(c) if c.is_ascii_digit() || matches!(c, '-' | '+' | '.') => {
                match self.rest().starts_with("...") {
                    true => {
                        self.at += 3;
                        Ok(Value::Null)
                    }
                    false => self.number(),
                }
            }
            Some(_) => {
                let start = self.at;
                let word = self.word();
                match WORDS.iter().find(|(name, _)| *name == word) {
                    Some((_, value)) => Ok(value.clone()),
                    None => {
                        self.at = start;
                        self.fail("a value")
                    }
                }
            }
            None => self.fail("a value"),
        }
    }

    fn pass(&mut self) {
        let mut depth = 0usize;
        while let Some(c) = self.peek() {
            match c {
                '"' | '\'' => {
                    let _ = self.quoted();
                    continue;
                }
                ',' | ')' if depth == 0 => return,
                '[' | '(' | '{' => depth += 1,
                ']' | ')' | '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    fn keyword(&mut self) -> Option<&'a str> {
        let start = self.skip().at;
        let name = self.word();
        let assigned =
            !name.is_empty() && self.skip().peek() == Some('=') && !self.rest().starts_with("==");
        match assigned {
            true => {
                self.bump();
                Some(name)
            }
            false => {
                self.at = start;
                None
            }
        }
    }

    pub fn arguments(&mut self) -> Result<Call, LiteralError> {
        self.eat('(')?;
        let mut call = Call::default();
        while self.skip().peek() != Some(')') {
            match self.keyword() {
                Some(name) => {
                    call.kwargs.insert(name.to_owned(), self.value()?);
                }
                None => call.args.push(self.value()?),
            }
            match self.skip().peek() {
                Some(',') => {
                    self.bump();
                }
                Some(')') => {}
                _ => return self.fail(", or )"),
            }
        }
        self.bump();
        Ok(call)
    }
}

pub fn value(text: &str) -> Result<Value, LiteralError> {
    Reader::new(text).value()
}

fn head(line: &str) -> Option<(usize, &str)> {
    let mut at = 0;
    while let Some(start) = line[at..].find(|c: char| c.is_alphabetic() || c == '_') {
        let begin = at + start;
        let end = line[begin..]
            .find(|c: char| !(identifier(c) || c == '.'))
            .map_or(line.len(), |length| begin + length);
        if line[end..].trim_start().starts_with('(') {
            return Some((end, &line[begin..end]));
        }
        at = end.max(begin + 1);
    }
    None
}

pub fn call(source: &str) -> Result<Call, LiteralError> {
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        let code = line.trim_start();
        let skipped = SKIPPED.iter().any(|word| code.starts_with(word));
        if let Some((end, name)) = head(line).filter(|_| !skipped) {
            let mut reader = Reader::new(source);
            reader.at = offset + end;
            let mut call = reader.arguments()?;
            call.name = name.rsplit('.').next().unwrap_or(name).to_owned();
            return Ok(call);
        }
        offset += line.len();
    }
    Err(LiteralError("no call in the source".into()))
}

pub fn kwargs(source: &str) -> Result<Map<String, Value>, LiteralError> {
    Reader::new(&format!("({source})"))
        .arguments()
        .map(|call| call.kwargs)
}

pub fn signature(text: &str) -> Vec<(String, Option<Value>)> {
    let mut reader = Reader::new(text);
    if reader.eat('(').is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    while reader.skip().peek().is_some_and(|c| c != ')') {
        let marked = reader.peek().is_some_and(|c| matches!(c, '$' | '*' | '/'));
        while reader.peek().is_some_and(|c| matches!(c, '$' | '*' | '/')) {
            reader.bump();
        }
        let name = reader.word().to_owned();
        let default = match reader.skip().peek() == Some('=') {
            true => {
                reader.bump();
                let start = reader.at;
                Some(reader.value().unwrap_or_else(|_| {
                    reader.at = start;
                    reader.pass();
                    Value::Null
                }))
            }
            false => None,
        };
        let named = !name.is_empty() && !marked;
        named.then(|| out.push((name, default)));
        reader.pass();
        if reader.peek() == Some(',') {
            reader.bump();
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_python_literals_into_json() {
        assert_eq!(
            value("[1, 2.5, -3e2, 'a\\'b', \"c\\n\", True, None, (4, 5)]").unwrap(),
            json!([1, 2.5, -300.0, "a'b", "c\n", true, null, [4, 5]])
        );
        assert_eq!(
            value("{'a': [1, 2], 3: {'b': False}}").unwrap(),
            json!({ "a": [1, 2], "3": { "b": false } })
        );
        assert!(value("[1, oops]").is_err());
        assert!(value("'open").is_err());
    }

    #[test]
    fn reads_a_demo_call_with_its_title_and_keywords() {
        let source = "import seraplot as sp\n\nc = sp.arc_diagram3d(\n    \"Bilateral demo\",\n    labels=[\"A\",\"B\"], edges_i=[0,1],\n    variant=\"bilateral\"\n)\n";
        let read = call(source).unwrap();
        assert_eq!(read.name, "arc_diagram3d");
        assert_eq!(read.args, vec![json!("Bilateral demo")]);
        assert_eq!(read.kwargs["labels"], json!(["A", "B"]));
        assert_eq!(read.kwargs["variant"], json!("bilateral"));
        assert!(call("import seraplot as sp\n").is_err());
    }

    #[test]
    fn reads_bare_keyword_lists() {
        let read = kwargs("labels=[\"Q1\",\"Q2\"], values=[1,2], show=True").unwrap();
        assert_eq!(
            Value::Object(read),
            json!({ "labels": ["Q1", "Q2"], "values": [1, 2], "show": true })
        );
    }

    #[test]
    fn reads_text_signatures_and_skips_markers() {
        assert_eq!(
            signature("($self, /, index, color=None, width=2.0, *, dash='--', **kwargs)"),
            vec![
                ("index".into(), None),
                ("color".into(), Some(Value::Null)),
                ("width".into(), Some(json!(2.0))),
                ("dash".into(), Some(json!("--"))),
            ]
        );
        assert_eq!(
            signature("($self, /, keep, opacity=<object>, values=(1, 2))"),
            vec![
                ("keep".into(), None),
                ("opacity".into(), Some(Value::Null)),
                ("values".into(), Some(json!([1, 2]))),
            ]
        );
        assert!(signature("").is_empty());
    }
}
