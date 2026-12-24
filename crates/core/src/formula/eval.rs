use std::borrow::Cow;

use super::{
    function::Function,
    operator::{Infix, Prefix},
    parse::Expr,
    value::{Type, Value},
    Fault,
};
use crate::store::{Column, ColumnBuilder, Table};

const CHUNK: usize = 16_384;

pub trait Frame: Sync {
    fn column(&self, name: &str) -> Option<&Column>;

    fn rows(&self) -> usize;
}

impl Frame for Table {
    fn column(&self, name: &str) -> Option<&Column> {
        Table::column(self, name)
    }

    fn rows(&self) -> usize {
        self.shape().0
    }
}

pub struct Layers<'a>(pub &'a Table, pub &'a [(String, Column)]);

impl Frame for Layers<'_> {
    fn column(&self, name: &str) -> Option<&Column> {
        self.1
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, column)| column)
            .or_else(|| self.0.column(name))
    }

    fn rows(&self) -> usize {
        self.0.shape().0
    }
}

enum Node<'t> {
    Value(Value<'t>),
    Column(&'t Column),
    Call(&'static Function, Vec<Node<'t>>),
    Prefix(&'static Prefix, Box<Node<'t>>),
    Infix(&'static Infix, Box<Node<'t>>, Box<Node<'t>>),
}

impl<'t> Node<'t> {
    fn bind(expr: &'t Expr, frame: &'t dyn Frame) -> Result<Self, Fault> {
        Ok(match expr {
            Expr::Number(n) => Node::Value(Value::Number(*n)),
            Expr::Text(text) => Node::Value(Value::Text(Cow::Borrowed(text))),
            Expr::Bool(flag) => Node::Value(Value::Bool(*flag)),
            Expr::Null => Node::Value(Value::Null),
            Expr::Column(name, (start, end)) => Node::Column(
                frame
                    .column(name)
                    .ok_or_else(|| Fault::new(format!("no column named {name}"), *start, *end))?,
            ),
            Expr::Call(function, args, _) => Node::Call(
                function,
                args.iter()
                    .map(|arg| Node::bind(arg, frame))
                    .collect::<Result<_, _>>()?,
            ),
            Expr::Prefix(op, operand) => Node::Prefix(op, Box::new(Node::bind(operand, frame)?)),
            Expr::Infix(op, left, right) => Node::Infix(
                op,
                Box::new(Node::bind(left, frame)?),
                Box::new(Node::bind(right, frame)?),
            ),
        })
    }

    fn eval(&self, row: usize) -> Value<'t> {
        match self {
            Node::Value(value) => value.clone(),
            Node::Column(column) => Value::from_cell(column.cell(row)),
            Node::Call(function, args) => {
                let values: Vec<Value<'t>> = args.iter().map(|arg| arg.eval(row)).collect();
                function.eval(&values)
            }
            Node::Prefix(op, operand) => op.eval(operand.eval(row)),
            Node::Infix(op, left, right) => op.eval(left.eval(row), right.eval(row)),
        }
    }
}

pub fn kind(expr: &Expr, frame: &dyn Frame) -> Type {
    match expr {
        Expr::Number(_) => Type::Number,
        Expr::Text(_) => Type::Text,
        Expr::Bool(_) => Type::Bool,
        Expr::Null => Type::Any,
        Expr::Column(name, _) => frame
            .column(name)
            .map_or(Type::Any, |column| Type::of(column.kind())),
        Expr::Call(function, args, _) => {
            let types: Vec<Type> = args.iter().map(|arg| kind(arg, frame)).collect();
            function.returns(&types)
        }
        Expr::Prefix(op, _) => op.kind(),
        Expr::Infix(op, _, _) => op.kind(),
    }
}

pub fn column(expr: &Expr, frame: &dyn Frame) -> Result<Column, Fault> {
    let node = Node::bind(expr, frame)?;
    let rows = frame.rows();
    let starts: Vec<usize> = (0..rows).step_by(CHUNK).collect();
    let parts = crate::pool::map(&starts, |start| {
        let mut builder = ColumnBuilder::default();
        (*start..(*start + CHUNK).min(rows)).for_each(|row| builder.push(node.eval(row).cell()));
        builder
    });
    let mut whole = ColumnBuilder::default();
    parts.into_iter().for_each(|part| whole.append(part));
    Ok(whole.finish())
}

pub fn values(
    expr: &Expr,
    frame: &dyn Frame,
    rows: std::ops::Range<usize>,
) -> Result<Vec<Value<'static>>, Fault> {
    let node = Node::bind(expr, frame)?;
    Ok(rows
        .filter(|row| *row < frame.rows())
        .map(|row| node.eval(row).into_owned())
        .collect())
}
