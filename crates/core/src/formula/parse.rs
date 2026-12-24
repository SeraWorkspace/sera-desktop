use super::{
    function::{self, Function},
    operator::{self, Infix, Prefix},
    token::{tokens, Span, Token},
    Fault,
};

pub enum Expr {
    Number(f64),
    Text(String),
    Bool(bool),
    Null,
    Column(String, Span),
    Call(&'static Function, Vec<Expr>, Span),
    Prefix(&'static Prefix, Box<Expr>),
    Infix(&'static Infix, Box<Expr>, Box<Expr>),
}

struct Parser {
    tokens: Vec<(Token, Span)>,
    at: usize,
    end: usize,
}

impl Parser {
    fn peek(&self) -> Option<&(Token, Span)> {
        self.tokens.get(self.at)
    }

    fn here(&self) -> Span {
        self.peek().map_or((self.end, self.end), |(_, span)| *span)
    }

    fn symbol(&self, wanted: &str) -> bool {
        matches!(self.peek(), Some((Token::Symbol(s), _)) if *s == wanted)
    }

    fn expect(&mut self, wanted: &str, context: &str) -> Result<Span, Fault> {
        match self.symbol(wanted) {
            true => {
                self.at += 1;
                Ok(self.tokens[self.at - 1].1)
            }
            false => {
                let (start, end) = self.here();
                Err(Fault::new(
                    format!("{context}: expected {wanted}"),
                    start,
                    end,
                ))
            }
        }
    }

    fn infix(&self) -> Option<&'static Infix> {
        match self.peek()? {
            (Token::Symbol(s), _) => operator::infix(s),
            (Token::Name(name), _) => operator::infix(name),
            _ => None,
        }
    }

    fn expression(&mut self, floor: u8) -> Result<Expr, Fault> {
        let mut left = self.prefix()?;
        while let Some(op) = self.infix().filter(|op| op.precedence() >= floor) {
            self.at += 1;
            let next = match op.right() {
                true => op.precedence(),
                false => op.precedence() + 1,
            };
            let right = self.expression(next)?;
            left = Expr::Infix(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn prefix(&mut self) -> Result<Expr, Fault> {
        let Some((token, span)) = self.peek().cloned() else {
            return Err(Fault::new("the formula ends too early", self.end, self.end));
        };
        let unary = match &token {
            Token::Symbol(s) => operator::prefix(s),
            Token::Name(name) if !(self.called() && function::find(name).is_some()) => {
                operator::prefix(name)
            }
            _ => None,
        };
        if let Some(op) = unary {
            self.at += 1;
            let operand = self.expression(op.precedence())?;
            return Ok(Expr::Prefix(op, Box::new(operand)));
        }
        self.at += 1;
        match token {
            Token::Number(n) => Ok(Expr::Number(n)),
            Token::Text(text) => Ok(Expr::Text(text)),
            Token::Quoted(name) => Ok(Expr::Column(name, span)),
            Token::Symbol("+") => self.prefix(),
            Token::Symbol("(") => {
                let inner = self.expression(0)?;
                self.expect(")", "close the bracket")?;
                Ok(inner)
            }
            Token::Name(name) if self.symbol("(") => self.call(&name, span),
            Token::Name(name) => Ok(match name.to_ascii_lowercase().as_str() {
                "true" => Expr::Bool(true),
                "false" => Expr::Bool(false),
                "null" => Expr::Null,
                _ => Expr::Column(name, span),
            }),
            Token::Symbol(s) => Err(Fault::new(
                format!("{s} cannot start a value"),
                span.0,
                span.1,
            )),
        }
    }

    fn called(&self) -> bool {
        matches!(self.tokens.get(self.at + 1), Some((Token::Symbol("("), _)))
    }

    fn call(&mut self, name: &str, span: Span) -> Result<Expr, Fault> {
        let function = function::find(name)
            .ok_or_else(|| Fault::new(format!("no function named {name}"), span.0, span.1))?;
        self.expect("(", name)?;
        let mut args = Vec::new();
        if !self.symbol(")") {
            loop {
                args.push(self.expression(0)?);
                match self.symbol(",") || self.symbol(";") {
                    true => self.at += 1,
                    false => break,
                }
            }
        }
        let close = self.expect(")", &format!("close {name}"))?;
        let whole = (span.0, close.1);
        if !function.accepts(args.len()) {
            return Err(Fault::new(function.arity(), whole.0, whole.1));
        }
        function
            .check(&args)
            .map_err(|message| Fault::new(message, whole.0, whole.1))?;
        Ok(Expr::Call(function, args, whole))
    }
}

pub fn parse(text: &str) -> Result<Expr, Fault> {
    let end = text.chars().count();
    let tokens = tokens(text)?;
    if tokens.is_empty() {
        return Err(Fault::new("write a formula", 0, 0));
    }
    let mut parser = Parser { tokens, at: 0, end };
    let expr = parser.expression(0)?;
    match parser.peek() {
        None => Ok(expr),
        Some((_, (start, finish))) => Err(Fault::new(
            "an operator or a comma is missing here",
            *start,
            *finish,
        )),
    }
}
