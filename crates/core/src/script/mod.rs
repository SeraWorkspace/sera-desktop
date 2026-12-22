mod frame;
mod memo;
mod output;
mod transform;
mod verb;

use std::{
    cell::RefCell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use rhai::{Dynamic, Engine, EvalAltResult, FuncArgs, ParseError, Position, Scope, AST};

use crate::{cache::Fingerprint, store::Table};

pub use frame::Frame;
pub use memo::{Done, Memo, Seed, DEFAULT_MEMO_BUDGET};
pub use output::{target, Output};
pub use verb::{all as verbs, Verb};

const NAME: &str = "table";
const TICK: u64 = 1 << 12;
const STRING: usize = 1 << 24;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Script {
    pub name: String,
    pub code: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault {
    pub index: usize,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Log {
    pub index: usize,
    pub text: String,
}

#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub time: Duration,
    pub logs: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(30),
            logs: 500,
        }
    }
}

#[derive(Default)]
pub struct Outcome {
    pub table: Option<Table>,
    pub faults: Vec<Fault>,
    pub outputs: Vec<Output>,
    pub logs: Vec<Log>,
    pub hits: Vec<usize>,
    pub elapsed: Duration,
}

#[derive(Default)]
pub struct Collected {
    index: usize,
    limit: usize,
    outputs: Vec<Output>,
    logs: Vec<Log>,
    tables: Vec<(String, Arc<Table>)>,
}

impl Collected {
    pub fn table(&self, name: &str) -> Result<Arc<Table>, String> {
        self.tables
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, t)| t.clone())
            .ok_or_else(|| {
                let open: Vec<_> = self.tables.iter().map(|(n, _)| n.as_str()).collect();
                format!(
                    "no open dataset named {name}, open ones are: {}",
                    open.join(", ")
                )
            })
    }

    fn log(&mut self, text: &str) {
        if self.logs.len() < self.limit {
            self.logs.push(Log {
                index: self.index,
                text: text.to_owned(),
            });
        }
    }
}

pub type Shared = Rc<RefCell<Collected>>;

fn engine(shared: &Shared, deadline: Instant) -> Engine {
    let mut engine = Engine::new();
    engine
        .disable_symbol("eval")
        .set_max_call_levels(64)
        .set_max_expr_depths(128, 64)
        .set_max_string_size(STRING)
        .register_type_with_name::<Frame>("Table")
        .register_fn("to_string", |frame: &mut Frame| frame.summary())
        .register_fn("to_debug", |frame: &mut Frame| frame.summary());
    let printing = shared.clone();
    engine.on_print(move |text| printing.borrow_mut().log(text));
    let debugging = shared.clone();
    engine.on_debug(move |text, _, _| debugging.borrow_mut().log(text));
    engine.on_progress(move |operations| {
        (operations % TICK == 0 && Instant::now() > deadline).then_some(Dynamic::UNIT)
    });
    verbs().for_each(|verb| verb.register(&mut engine, shared));
    engine
}

fn library(engine: &Engine) -> AST {
    crate::plugin::installed()
        .iter()
        .filter_map(|plugin| engine.compile(&plugin.code).ok())
        .fold(AST::empty(), |all, ast| {
            all.merge(&ast.clone_functions_only())
        })
}

pub fn compile(code: &str) -> Result<AST, Fault> {
    engine(&Shared::default(), Instant::now())
        .compile(code)
        .map_err(|error| parsed(0, error))
}

pub fn call(
    code: &str,
    function: &str,
    args: impl FuncArgs,
    limits: Limits,
) -> Result<Dynamic, Fault> {
    let engine = engine(&Shared::default(), Instant::now() + limits.time);
    let ast = engine.compile(code).map_err(|error| parsed(0, error))?;
    engine
        .call_fn::<Dynamic>(&mut Scope::new(), &ast, function, args)
        .map_err(|error| failed(0, *error, limits))
}

fn located(index: usize, position: Position, message: String) -> Fault {
    Fault {
        index,
        line: position.line(),
        column: position.position(),
        message,
    }
}

fn parsed(index: usize, error: ParseError) -> Fault {
    located(index, error.1, error.0.to_string())
}

fn innermost(mut error: EvalAltResult) -> (EvalAltResult, Position) {
    let mut outer = error.position();
    loop {
        match error {
            EvalAltResult::ErrorInFunctionCall(_, _, inner, at) => {
                outer = if at.is_none() { outer } else { at };
                error = *inner;
            }
            other => return (other, outer),
        }
    }
}

fn failed(index: usize, error: EvalAltResult, limits: Limits) -> Fault {
    let (mut error, outer) = innermost(error);
    let position = match error.take_position() {
        at if at.is_none() => outer,
        at => at,
    };
    let message = match error {
        EvalAltResult::ErrorRuntime(value, _) => value.to_string(),
        EvalAltResult::ErrorDataRace(..) => {
            format!("a closure cannot use `{NAME}` while it is being changed, read the row or value it receives instead")
        }
        EvalAltResult::ErrorTerminated(..) => format!(
            "stopped after {} s, the pipeline took too long",
            limits.time.as_secs_f64()
        ),
        other => other.to_string(),
    };
    located(index, position, message)
}

fn step(
    engine: &Engine,
    library: &AST,
    frame: Frame,
    script: &Script,
    index: usize,
    limits: Limits,
) -> Result<Frame, Fault> {
    let ast = library.merge(
        &engine
            .compile(&script.code)
            .map_err(|error| parsed(index, error))?,
    );
    let mut scope = Scope::new();
    scope.push(NAME, frame);
    let result = engine
        .eval_ast_with_scope::<Dynamic>(&mut scope, &ast)
        .map_err(|error| failed(index, *error, limits))?;
    result
        .try_cast::<Frame>()
        .or_else(|| scope.get_value::<Frame>(NAME))
        .ok_or_else(|| {
            located(
                index,
                Position::NONE,
                format!("`{NAME}` no longer holds a table, leave it as one or end with a table"),
            )
        })
}

pub fn run(table: &Table, scripts: &[Script], limits: Limits) -> Outcome {
    run_with(table, scripts, limits, Vec::new())
}

pub fn run_with(
    table: &Table,
    scripts: &[Script],
    limits: Limits,
    tables: Vec<(String, Arc<Table>)>,
) -> Outcome {
    let keys = vec![None; scripts.len()];
    execute(table, scripts, limits, tables, None, keys)
}

pub fn run_memo(
    table: &Table,
    scripts: &[Script],
    limits: Limits,
    tables: Vec<(String, Arc<Table>)>,
    memo: &Memo,
    seed: Seed,
    others: &[(String, Fingerprint)],
) -> Outcome {
    let mut keys = vec![None; scripts.len()];
    seed.keys(scripts, others)
        .for_each(|(index, key)| keys[index] = Some(key));
    execute(table, scripts, limits, tables, Some(memo), keys)
}

fn replay(shared: &Shared, index: usize, done: &Done) -> Frame {
    let mut collected = shared.borrow_mut();
    collected.index = index;
    collected.outputs.extend(done.outputs.iter().cloned());
    done.logs.iter().for_each(|text| collected.log(text));
    Frame(done.table.clone())
}

fn execute(
    table: &Table,
    scripts: &[Script],
    limits: Limits,
    tables: Vec<(String, Arc<Table>)>,
    memo: Option<&Memo>,
    keys: Vec<Option<Fingerprint>>,
) -> Outcome {
    let enabled: Vec<_> = scripts
        .iter()
        .enumerate()
        .filter(|(_, s)| s.enabled)
        .collect();
    if enabled.is_empty() {
        return Outcome::default();
    }
    let started = Instant::now();
    let shared = Shared::new(RefCell::new(Collected {
        limit: limits.logs,
        tables,
        ..Collected::default()
    }));
    let engine = engine(&shared, started + limits.time);
    let library = library(&engine);
    let mut frame = Frame::new(table.clone());
    let mut faults = Vec::new();
    let mut hits = Vec::new();
    let mut changed = false;
    let mut sound = true;
    for (index, script) in enabled {
        let key = keys[index].filter(|_| sound);
        if let Some(done) = memo.zip(key).and_then(|(memo, key)| memo.get(key)) {
            frame = replay(&shared, index, &done);
            hits.push(index);
            changed = true;
            continue;
        }
        let (kept, logged) = {
            let mut collected = shared.borrow_mut();
            collected.index = index;
            (collected.outputs.len(), collected.logs.len())
        };
        match step(&engine, &library, frame.clone(), script, index, limits) {
            Ok(next) => {
                frame = next;
                changed = true;
                if let Some((memo, key)) = memo.zip(key) {
                    let collected = shared.borrow();
                    memo.keep(
                        key,
                        Done {
                            table: frame.0.clone(),
                            outputs: collected.outputs[kept..].to_vec(),
                            logs: collected.logs[logged..]
                                .iter()
                                .map(|log| log.text.clone())
                                .collect(),
                        },
                    );
                }
            }
            Err(fault) => {
                shared.borrow_mut().outputs.truncate(kept);
                faults.push(fault);
                sound = false;
            }
        }
    }
    drop(engine);
    let collected = Rc::try_unwrap(shared)
        .map(RefCell::into_inner)
        .unwrap_or_default();
    Outcome {
        table: changed.then(|| Table::clone(frame.table())),
        faults,
        outputs: collected.outputs,
        logs: collected.logs,
        hits,
        elapsed: started.elapsed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Cell, Kind, TableBuilder};

    fn table() -> Table {
        let mut builder = TableBuilder::new(["City ", "sales", "note"]);
        [
            ["  paris", "3", "a  b"],
            ["lyon", "", ""],
            ["paris", "5", "x"],
            ["", "", ""],
            ["nice", "7", "y"],
        ]
        .iter()
        .for_each(|row| builder.push_row(row.iter().copied()));
        builder.finish()
    }

    fn script(code: &str) -> Script {
        Script {
            name: "step".into(),
            code: code.into(),
            enabled: true,
        }
    }

    fn quick() -> Limits {
        Limits {
            time: Duration::from_millis(300),
            ..Limits::default()
        }
    }

    fn once(code: &str) -> Outcome {
        run(&table(), &[script(code)], quick())
    }

    fn cells(table: &Table, name: &str) -> Vec<String> {
        let column = table.column(name).unwrap();
        (0..column.len())
            .map(|row| column.cell(row).to_string())
            .collect()
    }

    #[test]
    fn cleans_renames_and_saves_a_table() {
        let outcome = once(
            r#"
            table.rename("City ", "city");
            table.drop_empty();
            table.fill("sales", 0);
            table.add("double", |row| row.sales * 2);
            table.keep_where("sales", ">", 1);
            table.sort("sales", "desc");
            table.drop("note");
            print(`kept ${table.rows} rows`);
            table.save("clean.csv");
            "#,
        );
        assert!(outcome.faults.is_empty(), "{:?}", outcome.faults);
        let result = outcome.table.unwrap();
        assert_eq!(result.names(), ["city", "sales", "double"]);
        assert_eq!(cells(&result, "city"), ["nice", "paris", "paris"]);
        assert_eq!(cells(&result, "double"), ["14", "10", "6"]);
        assert_eq!(result.kind("double"), Some(Kind::Numeric));
        assert_eq!(outcome.outputs.len(), 1);
        assert_eq!(outcome.outputs[0].name, "clean.csv");
        assert_eq!(outcome.outputs[0].table.shape(), (3, 3));
        assert_eq!(outcome.logs[0].text, "kept 3 rows");
    }

    #[test]
    fn closures_text_verbs_and_a_returned_table() {
        let outcome = once(
            r#"
            table.trim();
            table.upper("City ");
            table.filter(|row| row["City "] != ());
            table.map("note", |v| if v == () { "none" } else { v });
            table.replace("note", "A B", "ab");
            table.dedupe(["City "]);
            let copy = table;
            copy.keep(["note", "City "]);
            copy
            "#,
        );
        assert!(outcome.faults.is_empty(), "{:?}", outcome.faults);
        let result = outcome.table.unwrap();
        assert_eq!(result.names(), ["note", "City "]);
        assert_eq!(cells(&result, "City "), ["PARIS", "LYON", "NICE"]);
        assert_eq!(cells(&result, "note"), ["a b", "none", "y"]);
    }

    #[test]
    fn steps_chain_and_broken_steps_report_their_line() {
        let scripts = [
            script("table.set(\"one\", 1);"),
            script("let x = 1;\n\ntable.rename(\"nope\", \"y\");"),
            script("table.add(\"two\", |row| row.one + 1);"),
            Script {
                enabled: false,
                ..script("table.drop(\"two\");")
            },
            script("table.filter(|row| row.sales.len() > 0);"),
            script("let = ;"),
        ];
        let outcome = run(&table(), &scripts, quick());
        let result = outcome.table.unwrap();
        assert_eq!(cells(&result, "two"), ["2"; 5]);
        let faults: Vec<_> = outcome.faults.iter().map(|f| (f.index, f.line)).collect();
        assert_eq!(faults, [(1, Some(3)), (4, Some(1)), (5, Some(1))]);
        assert!(outcome.faults[0].message.contains("no column named nope"));
    }

    #[test]
    fn a_failed_step_saves_nothing_and_endless_scripts_stop() {
        let outcome = once("table.save(\"a.csv\");\nthrow \"bad data\";");
        assert!(outcome.outputs.is_empty() && outcome.table.is_none());
        assert_eq!(outcome.faults[0].message, "bad data");
        assert_eq!(outcome.faults[0].line, Some(2));
        let endless = once("loop { }");
        assert!(endless.faults[0].message.contains("too long"));
        assert!(endless.elapsed < Duration::from_secs(5));
    }

    #[test]
    fn scripts_cannot_reach_files_modules_or_eval() {
        [
            "import \"os\" as os;",
            "eval(\"1\");",
            "open_file(\"x\")",
            "table.save(\"../up.csv\");",
            "table.add(\"n\", |row| table.rows);",
            "table = 3;",
        ]
        .iter()
        .for_each(|code| {
            let outcome = once(code);
            assert_eq!(outcome.faults.len(), 1, "{code}");
            assert!(outcome.outputs.is_empty(), "{code}");
        });
    }

    #[test]
    fn nothing_enabled_leaves_the_table_alone_and_casts_work() {
        let off = Script {
            enabled: false,
            ..script("table.drop(\"sales\");")
        };
        let outcome = run(&table(), &[off], quick());
        assert!(outcome.table.is_none() && outcome.faults.is_empty());
        let cast = once("table.cast(\"sales\", \"categorical\"); table.head(2);");
        let result = cast.table.unwrap();
        assert_eq!(result.kind("sales"), Some(Kind::Categorical));
        assert_eq!(result.column("sales").unwrap().cell(0), Cell::Text("3"));
        assert_eq!(result.shape().0, 2);
    }

    #[test]
    fn every_verb_has_a_signature_and_a_description() {
        let all: Vec<_> = verbs().collect();
        assert!(all.len() >= 20);
        assert!(all
            .iter()
            .all(|v| v.signature().contains(v.name()) && !v.description().is_empty()));
    }
}
