mod clean;
mod code;
mod date;
mod eval;
mod function;
mod logic;
mod math;
mod operator;
mod parse;
mod text;
mod token;
mod value;

use std::fmt;

use crate::store::Column;

pub use clean::{amount, moment, pattern, tidy, LOCALES, PARSE_NUMBER, PATTERNS};
pub use code::{Arg, Code, Language, Literal, Render};
pub use eval::{Frame, Layers};
pub use function::{all as functions, find as function, Check, Doc, Eval, Function, Returns};
pub use operator::{Infix, Prefix};
pub use parse::Expr;
pub use value::{Type, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Fault(pub String, pub usize, pub usize);

impl Fault {
    pub fn new(message: impl Into<String>, start: usize, end: usize) -> Self {
        Fault(message.into(), start, end)
    }

    pub fn message(&self) -> &str {
        &self.0
    }

    pub fn span(&self) -> (usize, usize) {
        (self.1, self.2)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub struct Formula(Expr);

impl Formula {
    pub fn parse(text: &str) -> Result<Formula, Fault> {
        parse::parse(text).map(Formula)
    }

    pub fn kind(&self, frame: &dyn Frame) -> Type {
        eval::kind(&self.0, frame)
    }

    pub fn column(&self, frame: &dyn Frame) -> Result<Column, Fault> {
        eval::column(&self.0, frame)
    }

    pub fn values(
        &self,
        frame: &dyn Frame,
        rows: std::ops::Range<usize>,
    ) -> Result<Vec<Value<'static>>, Fault> {
        eval::values(&self.0, frame, rows)
    }

    pub fn columns(&self) -> Vec<String> {
        let mut names = Vec::new();
        gather(&self.0, &mut names);
        names
    }

    pub fn code(&self, language: Language) -> String {
        match (&self.0, language) {
            (Expr::Number(n), Language::Polars) => format!("pl.lit({})", value::spell(*n)),
            (expr, language) => render(expr, language),
        }
    }
}

fn gather(expr: &Expr, names: &mut Vec<String>) {
    match expr {
        Expr::Column(name, _) if !names.contains(name) => names.push(name.clone()),
        Expr::Call(_, args, _) => args.iter().for_each(|arg| gather(arg, names)),
        Expr::Prefix(_, operand) => gather(operand, names),
        Expr::Infix(_, left, right) => {
            gather(left, names);
            gather(right, names);
        }
        _ => {}
    }
}

fn argument(expr: &Expr, language: Language) -> Arg {
    Arg {
        code: render(expr, language),
        literal: match expr {
            Expr::Number(n) => Some(Literal::Number(*n)),
            Expr::Text(text) => Some(Literal::Text(text.clone())),
            _ => None,
        },
    }
}

fn render(expr: &Expr, language: Language) -> String {
    match expr {
        Expr::Number(n) => value::spell(*n),
        Expr::Text(text) => language.text(text),
        Expr::Bool(flag) => language.truth(*flag),
        Expr::Null => language.null().to_owned(),
        Expr::Column(name, _) => language.column(name),
        Expr::Call(function, args, _) => {
            let args: Vec<Arg> = args.iter().map(|arg| argument(arg, language)).collect();
            function.code().render(language, &args)
        }
        Expr::Prefix(op, operand) => op.code().render(language, &[argument(operand, language)]),
        Expr::Infix(op, left, right) => op.code().render(
            language,
            &[argument(left, language), argument(right, language)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, Kind, Table, TableBuilder};

    fn sales() -> Table {
        let mut builder = TableBuilder::new(["order date", "region", "revenue", "cost", "label"]);
        [
            ["2024-01-31", "North", "1200", "700", "Paris - 75001"],
            ["2024-02-29", " south ", "800", "", "Lyon - 69002"],
            ["2025-03-15", "Écully", "", "50", "EU-1234 order"],
        ]
        .iter()
        .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn cells(text: &str) -> Vec<Value<'static>> {
        let table = sales();
        Formula::parse(text)
            .unwrap_or_else(|fault| panic!("{text}: {fault}"))
            .values(&table, 0..3)
            .unwrap_or_else(|fault| panic!("{text}: {fault}"))
    }

    fn text(value: &str) -> Value<'static> {
        Value::Text(value.to_owned().into())
    }

    #[test]
    fn arithmetic_follows_precedence_and_skips_empty_cells() {
        assert_eq!(
            cells("revenue - cost * 2"),
            [Value::Number(-200.0), Value::Null, Value::Null]
        );
        assert_eq!(cells("(revenue - cost) / 100")[0], Value::Number(5.0));
        assert_eq!(cells("2 ^ 3 ^ 2")[0], Value::Number(512.0));
        assert_eq!(cells("-2 ^ 2")[0], Value::Number(4.0));
        assert_eq!(cells("revenue % 500")[0], Value::Number(200.0));
        assert_eq!(cells("revenue / 0")[0], Value::Null);
        assert_eq!(cells("[order date]")[0], Value::Date(19_753.0 * value::DAY));
    }

    #[test]
    fn logic_picks_branches_and_fills_gaps() {
        assert_eq!(
            cells("if(revenue - coalesce(cost, 0) > 500, \"high\", \"low\")"),
            [text("low"), text("high"), text("low")]
        );
        assert_eq!(
            cells("case(revenue > 1000, 1, revenue > 500, 2, 3)"),
            [Value::Number(1.0), Value::Number(2.0), Value::Number(3.0)]
        );
        assert_eq!(
            cells("is_empty(cost) or not (revenue >= 1000)"),
            [Value::Bool(false), Value::Bool(true), Value::Null]
        );
        assert_eq!(
            cells("one_of(trim(region), \"North\", \"south\")"),
            [Value::Bool(true), Value::Bool(true), Value::Bool(false)]
        );
        assert_eq!(cells("between(revenue, 800, 1000)")[1], Value::Bool(true));
        assert_eq!(cells("max(cost, 100, null)")[2], Value::Number(100.0));
        assert_eq!(cells("round(revenue / 7, 2)")[0], Value::Number(171.43));
    }

    #[test]
    fn text_functions_cut_join_and_match() {
        assert_eq!(
            cells("split_part(label, \"-\", 2)"),
            [text("75001"), text("69002"), text("1234 order")]
        );
        assert_eq!(cells("split_part(label, \" \", 9)")[0], Value::Null);
        assert_eq!(
            cells("upper(left(region, 3)) & \"/\" & len(label)")[0],
            text("NOR/13")
        );
        assert_eq!(
            cells("regex_extract(label, \"[A-Z]{2}-\\d+\")")[2],
            text("EU-1234")
        );
        assert_eq!(
            cells("regex_extract(label, \"- (\\d{2})\")"),
            [text("75"), text("69"), Value::Null]
        );
        assert_eq!(
            cells("regex_replace(label, \"(\\w+) - (\\d+)\", \"$2 $1\")")[0],
            text("75001 Paris")
        );
        assert_eq!(
            cells("normalize(region)"),
            [text("north"), text("south"), text("ecully")]
        );
        assert_eq!(cells("concat(region, cost)")[1], text("south"));
        assert_eq!(cells("mid(label, 3, 3)")[0], text("ris"));
        assert_eq!(
            cells("number(right(label, 5)) + 1")[0],
            Value::Number(75002.0)
        );
    }

    #[test]
    fn dates_split_shift_and_compare() {
        assert_eq!(
            cells("year([order date]) * 100 + month([order date])"),
            [
                Value::Number(202_401.0),
                Value::Number(202_402.0),
                Value::Number(202_503.0)
            ]
        );
        assert_eq!(cells("quarter([order date])")[2], Value::Number(1.0));
        assert_eq!(cells("week([order date])")[0], Value::Number(5.0));
        assert_eq!(cells("weekday([order date])")[0], Value::Number(3.0));
        assert_eq!(
            cells("add_months([order date], 1)")[0],
            Value::Date(date::made(2024.0, 2.0, 29.0).unwrap())
        );
        assert_eq!(
            cells("date_diff([order date], date(2025, 1, 1), \"month\")")[0],
            Value::Number(12.0)
        );
        assert_eq!(
            cells("date_diff([order date], add_days([order date], 45))")[1],
            Value::Number(45.0)
        );
        assert_eq!(
            cells("trunc_date([order date], \"quarter\")")[2],
            Value::Date(date::made(2025.0, 1.0, 1.0).unwrap())
        );
        assert_eq!(cells("date(2025, 2, 30)")[0], Value::Null);
        assert_eq!(
            cells("[order date] < date(2025, 1, 1)"),
            [Value::Bool(true), Value::Bool(true), Value::Bool(false)]
        );
    }

    #[test]
    fn faults_say_what_is_wrong_and_where() {
        let fault = |text: &str| Formula::parse(text).err().map(|f| (f.0, f.1, f.2));
        assert_eq!(
            fault("revenue +"),
            Some(("the formula ends too early".into(), 9, 9))
        );
        assert_eq!(
            fault("teleport(revenue)"),
            Some(("no function named teleport".into(), 0, 8))
        );
        assert_eq!(
            fault("left(region)").map(|f| f.0),
            Some("left takes 2 values".into())
        );
        assert_eq!(
            fault("(revenue"),
            Some(("close the bracket: expected )".into(), 8, 8))
        );
        assert_eq!(fault("revenue cost").map(|f| (f.1, f.2)), Some((8, 12)));
        assert_eq!(
            fault("\"open").map(|f| f.0),
            Some("close the text with \"".into())
        );
        assert!(fault("regex_match(label, \"(\")").is_some());
        assert_eq!(fault("").map(|f| f.0), Some("write a formula".into()));
        let missing = Formula::parse("profit * 2").unwrap();
        assert_eq!(
            missing.column(&sales()).err(),
            Some(Fault::new("no column named profit", 0, 6))
        );
    }

    #[test]
    fn types_are_inferred_before_running() {
        let table = sales();
        let kind = |text: &str| Formula::parse(text).unwrap().kind(&table);
        assert_eq!(kind("revenue - cost"), Type::Number);
        assert_eq!(kind("if(revenue > 1, \"a\", null)"), Type::Text);
        assert_eq!(kind("if(revenue > 1, 1, \"a\")"), Type::Text);
        assert_eq!(kind("coalesce(cost, revenue)"), Type::Number);
        assert_eq!(kind("trunc_date([order date])"), Type::Date);
        assert_eq!(kind("revenue > 1"), Type::Bool);
        let column = Formula::parse("revenue > 1000")
            .unwrap()
            .column(&table)
            .unwrap();
        assert_eq!(column.kind(), Kind::Categorical);
        assert_eq!(column.cell(0), Cell::Text("true"));
        let dates = Formula::parse("add_days([order date], 1)")
            .unwrap()
            .column(&table)
            .unwrap();
        assert_eq!(dates.kind(), Kind::Date);
    }

    #[test]
    fn large_tables_evaluate_in_parallel_chunks() {
        let mut builder = TableBuilder::new(["n", "group"]);
        (0..40_000)
            .for_each(|i| builder.push_row([i.to_string(), ["a", "b", ""][i % 3].to_owned()]));
        let table = builder.finish();
        let column = Formula::parse("if(group = \"a\", n * 2, group)")
            .unwrap()
            .column(&table)
            .unwrap();
        assert_eq!(column.len(), 40_000);
        assert_eq!(column.cell(39_999), Cell::Text("79998"));
        assert_eq!(column.cell(39_998), Cell::Empty);
        assert_eq!(column.cell(39_997), Cell::Text("b"));
    }

    #[test]
    fn formulas_become_pandas_polars_and_sql() {
        let formula = Formula::parse(
            "if(revenue - coalesce(cost, 0) > 500 and contains(region, \"N\"), upper(region), \"other\")",
        )
        .unwrap();
        assert_eq!(
            formula.code(Language::Pandas),
            r#"np.where((((df["revenue"] - df["cost"].fillna(0)) > 500) & df["region"].str.contains("N", regex=False)), df["region"].str.upper(), "other")"#
        );
        assert_eq!(
            formula.code(Language::Polars),
            r#"pl.when((((pl.col("revenue") - pl.coalesce([pl.col("cost"), 0])) > 500) & pl.col("region").str.contains(pl.lit("N"), literal=True))).then(pl.col("region").str.to_uppercase()).otherwise(pl.lit("other"))"#
        );
        assert_eq!(
            formula.code(Language::Sql),
            r#"CASE WHEN ((("revenue" - COALESCE("cost", 0)) > 500) AND (POSITION('N' IN "region") > 0)) THEN UPPER("region") ELSE 'other' END"#
        );
        let dates = Formula::parse("date_diff([order date], today(), \"month\")").unwrap();
        assert_eq!(
            dates.code(Language::Pandas),
            r#"((pd.Series(pd.Timestamp.today().normalize(), index=df.index).dt.year - df["order date"].dt.year) * 12 + pd.Series(pd.Timestamp.today().normalize(), index=df.index).dt.month - df["order date"].dt.month)"#
        );
        assert_eq!(
            Formula::parse("regex_replace(label, \"(\\d+)\", \"<$1>\")")
                .unwrap()
                .code(Language::Pandas),
            r#"df["label"].str.replace("(\\d+)", "<\\1>", regex=True)"#
        );
        assert_eq!(
            Formula::parse("1").unwrap().code(Language::Polars),
            "pl.lit(1)"
        );
        assert_eq!(formula.columns(), ["revenue", "cost", "region"]);
    }

    #[test]
    fn every_function_is_documented_once_and_its_example_parses() {
        let names: Vec<&str> = functions().map(Function::name).collect();
        assert!(names.len() >= 30, "{} functions", names.len());
        assert!(names
            .iter()
            .all(|n| names.iter().filter(|m| *m == n).count() == 1));
        for function in functions() {
            assert!(
                !function.summary().is_empty() && function.signature().starts_with(function.name())
            );
            Formula::parse(function.example())
                .unwrap_or_else(|fault| panic!("{}: {fault}", function.example()));
        }
    }
}
