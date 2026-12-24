use super::Fault;

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Number(f64),
    Text(String),
    Name(String),
    Quoted(String),
    Symbol(&'static str),
}

pub type Span = (usize, usize);

const SYMBOLS: [&str; 22] = [
    "<=", ">=", "<>", "!=", "==", "&&", "||", "(", ")", ",", "+", "-", "*", "/", "%", "^", "&",
    "=", "<", ">", "!", ";",
];

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) -> String {
        let start = self.at;
        while self.peek(0).is_some_and(&keep) {
            self.at += 1;
        }
        self.chars[start..self.at].iter().collect()
    }

    fn number(&mut self) -> Result<Token, Fault> {
        let start = self.at;
        let mut text = self.take_while(|c| c.is_ascii_digit());
        if self.peek(0) == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
            text.push('.');
            text.push_str(&self.take_while(|c| c.is_ascii_digit()));
        }
        let exponent = matches!(self.peek(0), Some('e' | 'E'))
            && (self.peek(1).is_some_and(|c| c.is_ascii_digit())
                || (matches!(self.peek(1), Some('+' | '-'))
                    && self.peek(2).is_some_and(|c| c.is_ascii_digit())));
        if exponent {
            text.push('e');
            self.at += 1;
            if let Some(sign @ ('+' | '-')) = self.peek(0) {
                text.push(sign);
                self.at += 1;
            }
            text.push_str(&self.take_while(|c| c.is_ascii_digit()));
        }
        text.parse::<f64>()
            .map(Token::Number)
            .map_err(|_| Fault::new(format!("{text} is not a number"), start, self.at))
    }

    fn quoted(&mut self, close: char) -> Result<String, Fault> {
        let start = self.at;
        self.at += 1;
        let mut text = String::new();
        loop {
            match self.peek(0) {
                None => {
                    return Err(Fault::new(
                        format!("close the text with {close}"),
                        start,
                        self.at,
                    ))
                }
                Some('\\')
                    if close != ']'
                        && matches!(self.peek(1), Some(n) if n == close || n == '\\') =>
                {
                    text.push(self.peek(1).unwrap_or_default());
                    self.at += 2;
                }
                Some(c) if c == close && self.peek(1) == Some(close) && close != ']' => {
                    text.push(close);
                    self.at += 2;
                }
                Some(c) if c == close => {
                    self.at += 1;
                    return Ok(text);
                }
                Some(c) => {
                    text.push(c);
                    self.at += 1;
                }
            }
        }
    }

    fn symbol(&mut self) -> Option<&'static str> {
        SYMBOLS
            .iter()
            .find(|symbol| {
                symbol
                    .chars()
                    .enumerate()
                    .all(|(i, c)| self.peek(i) == Some(c))
            })
            .inspect(|symbol| self.at += symbol.chars().count())
            .copied()
    }
}

pub fn tokens(text: &str) -> Result<Vec<(Token, Span)>, Fault> {
    let mut reader = Reader {
        chars: text.chars().collect(),
        at: 0,
    };
    let mut out = Vec::new();
    while let Some(c) = reader.peek(0) {
        let start = reader.at;
        let token = match c {
            _ if c.is_whitespace() => {
                reader.at += 1;
                continue;
            }
            '0'..='9' => reader.number()?,
            '.' if reader.peek(1).is_some_and(|c| c.is_ascii_digit()) => reader.number()?,
            '"' | '\'' => Token::Text(reader.quoted(c)?),
            '[' => Token::Quoted(reader.quoted(']')?),
            _ if c.is_alphabetic() || c == '_' => {
                Token::Name(reader.take_while(|c| c.is_alphanumeric() || c == '_'))
            }
            _ => match reader.symbol() {
                Some(symbol) => Token::Symbol(symbol),
                None => {
                    return Err(Fault::new(
                        format!("{c} is not allowed here"),
                        start,
                        start + 1,
                    ))
                }
            },
        };
        out.push((token, (start, reader.at)));
    }
    Ok(out)
}
