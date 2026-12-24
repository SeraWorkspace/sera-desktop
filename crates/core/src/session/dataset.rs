use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    cache::Fingerprint,
    look::Look,
    paint::Rule,
    process::{self, Process},
    script::{self, Script},
    store::Table,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DatasetId(pub usize);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Producer(pub String, pub PathBuf);

impl Producer {
    pub fn name(&self) -> &str {
        &self.0
    }

    pub fn owner(&self) -> &Path {
        &self.1
    }

    pub fn key(&self) -> String {
        format!("{}#{}", self.1.to_string_lossy(), self.0)
    }
}

pub struct Dataset {
    pub id: DatasetId,
    pub path: PathBuf,
    pub section: Option<String>,
    pub fingerprint: Fingerprint,
    pub source: Arc<Table>,
    pub scripted: Arc<Table>,
    pub table: Arc<Table>,
    pub origin: Option<Arc<[u32]>>,
    pub processes: Vec<Process>,
    pub faults: Vec<(usize, String)>,
    pub effects: Vec<process::Effect>,
    pub columns: Option<Vec<String>>,
    pub scripts: Vec<Script>,
    pub failures: Vec<script::Fault>,
    pub logs: Vec<script::Log>,
    pub hits: Vec<usize>,
    pub state: Fingerprint,
    pub looks: BTreeMap<String, Look>,
    pub paints: BTreeMap<String, Vec<Rule>>,
    pub producer: Option<Producer>,
}

const LABEL: usize = 40;

fn relative(active: &[&Process]) -> Option<i64> {
    active
        .iter()
        .any(|p| p.operator == "period")
        .then(process::today)
}

fn clipped(section: &str) -> String {
    let flat = section.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(LABEL) {
        Some((end, _)) => format!(
            "{}…",
            flat[..end]
                .rsplit_once(' ')
                .map_or(&flat[..end], |(head, _)| head)
        ),
        None => flat,
    }
}

impl Dataset {
    pub fn new(id: DatasetId, path: &Path, fingerprint: Fingerprint, table: Arc<Table>) -> Self {
        Self {
            id,
            path: path.to_owned(),
            section: None,
            fingerprint,
            source: table.clone(),
            scripted: table.clone(),
            table,
            origin: None,
            processes: Vec::new(),
            faults: Vec::new(),
            effects: Vec::new(),
            columns: None,
            scripts: Vec::new(),
            failures: Vec::new(),
            logs: Vec::new(),
            hits: Vec::new(),
            state: fingerprint,
            looks: BTreeMap::new(),
            paints: BTreeMap::new(),
            producer: None,
        }
    }

    pub fn in_section(mut self, section: Option<&str>) -> Self {
        self.section = section.map(str::to_owned);
        self
    }

    pub fn file(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }

    pub fn name(&self) -> String {
        if let Some(producer) = &self.producer {
            return producer.name().to_owned();
        }
        match &self.section {
            Some(section) => format!("{} › {}", self.file(), clipped(section)),
            None => self.file().to_owned(),
        }
    }

    pub fn key(&self) -> String {
        if let Some(producer) = &self.producer {
            return producer.key();
        }
        let path = self.path.to_string_lossy();
        match &self.section {
            Some(section) => format!("{path}#{section}"),
            None => path.into_owned(),
        }
    }

    pub fn process(&mut self, processes: Vec<Process>) {
        let outcome = process::apply(&self.scripted, &processes);
        self.table = outcome
            .table
            .map_or_else(|| self.scripted.clone(), Arc::new);
        self.origin = outcome.origin.map(Arc::from);
        self.faults = outcome.faults;
        self.effects = outcome.effects;
        self.columns = outcome.columns;
        let scripts: Vec<_> = self.scripts.iter().filter(|s| s.enabled).collect();
        let active: Vec<_> = processes.iter().filter(|p| p.enabled).collect();
        self.state = match scripts.is_empty() && active.is_empty() {
            true => self.fingerprint,
            false => {
                self.fingerprint
                    .combine(Fingerprint::of(&(&scripts, &active, relative(&active))))
            }
        };
        self.processes = processes;
    }

    pub fn script(
        &mut self,
        scripts: Vec<Script>,
        outcome: script::Outcome,
    ) -> Vec<script::Output> {
        self.scripted = outcome.table.map_or_else(|| self.source.clone(), Arc::new);
        self.scripts = scripts;
        self.failures = outcome.faults;
        self.logs = outcome.logs;
        self.hits = outcome.hits;
        let processes = std::mem::take(&mut self.processes);
        self.process(processes);
        outcome.outputs
    }

    pub fn run(&mut self, scripts: Vec<Script>, limits: script::Limits) -> Vec<script::Output> {
        let outcome = script::run(&self.source, &scripts, limits);
        self.script(scripts, outcome)
    }

    pub fn reload(&mut self, fingerprint: Fingerprint, table: Arc<Table>) {
        self.fingerprint = fingerprint;
        self.source = table;
    }

    pub fn source_row(&self, row: usize) -> usize {
        self.origin
            .as_ref()
            .map_or(row, |origin| origin[row] as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn names_a_section_and_clips_long_queries() {
        let table = Arc::new(TableBuilder::new(["n"]).finish());
        let open = |section: Option<&str>| {
            Dataset::new(
                DatasetId(0),
                Path::new("dir/shop.db"),
                Fingerprint(1),
                table.clone(),
            )
            .in_section(section)
        };
        assert_eq!(open(None).name(), "shop.db");
        assert_eq!(open(Some("orders")).name(), "shop.db › orders");
        let query = open(Some(
            "SELECT region,\n  SUM(amount) AS revenue\nFROM orders GROUP BY region",
        ));
        assert_eq!(
            query.name(),
            "shop.db › SELECT region, SUM(amount) AS revenue…"
        );
        assert_ne!(query.key(), open(Some("orders")).key());
        assert_eq!(open(None).key(), Path::new("dir/shop.db").to_string_lossy());
    }

    #[test]
    fn a_produced_dataset_keeps_its_name_and_key_across_files() {
        let table = Arc::new(TableBuilder::new(["n"]).finish());
        let mut dataset = Dataset::new(
            DatasetId(0),
            Path::new("tmp/df-1.arrow"),
            Fingerprint(1),
            table,
        );
        dataset.producer = Some(Producer("sales".into(), PathBuf::from("book.ipynb")));
        let key = dataset.key();
        dataset.path = PathBuf::from("tmp/df-2.arrow");
        assert_eq!((dataset.name(), dataset.key()), ("sales".to_owned(), key));
        assert!(dataset.key().ends_with("book.ipynb#sales"));
    }

    #[test]
    fn processing_keeps_the_source_and_maps_rows_back() {
        let mut builder = TableBuilder::new(["n"]);
        ["1", "2", "3"].iter().for_each(|v| builder.push_row([*v]));
        let mut dataset = Dataset::new(
            DatasetId(0),
            Path::new("n.csv"),
            Fingerprint(7),
            Arc::new(builder.finish()),
        );
        let drop_two = Process {
            action: "drop_where".into(),
            enabled: true,
            column: "n".into(),
            operator: "eq".into(),
            value: "2".into(),
            ..Process::default()
        };
        dataset.process(vec![drop_two.clone()]);
        assert_eq!(
            (dataset.table.shape(), dataset.source.shape()),
            ((2, 1), (3, 1))
        );
        assert_eq!(dataset.source_row(1), 2);
        assert_ne!(dataset.state, dataset.fingerprint);
        dataset.process(Vec::new());
        assert!(Arc::ptr_eq(&dataset.table, &dataset.source));
        assert_eq!((dataset.source_row(1), dataset.state), (1, Fingerprint(7)));
    }

    #[test]
    fn scripts_run_before_processes_and_change_the_state() {
        let mut builder = TableBuilder::new(["n"]);
        ["1", "2", "3", "4"]
            .iter()
            .for_each(|v| builder.push_row([*v]));
        let mut dataset = Dataset::new(
            DatasetId(0),
            Path::new("n.csv"),
            Fingerprint(7),
            Arc::new(builder.finish()),
        );
        dataset.process(vec![Process {
            action: "keep_where".into(),
            enabled: true,
            column: "twice".into(),
            operator: "gt".into(),
            value: "4".into(),
            ..Process::default()
        }]);
        assert_eq!(dataset.faults.len(), 1);
        let twice = Script {
            name: "twice".into(),
            code: "table.add(\"twice\", |row| row.n * 2); table.save(\"out\");".into(),
            enabled: true,
        };
        let outputs = dataset.run(vec![twice.clone()], script::Limits::default());
        assert_eq!(outputs[0].name, "out.csv");
        assert!(dataset.faults.is_empty() && dataset.failures.is_empty());
        assert_eq!(dataset.table.shape(), (2, 2));
        assert_eq!(dataset.scripted.shape(), (4, 2));
        assert_eq!(dataset.source.shape(), (4, 1));
        assert_eq!(dataset.source_row(0), 2);
        let scripted = dataset.state;
        let off = Script {
            enabled: false,
            ..twice
        };
        dataset.run(vec![off], script::Limits::default());
        assert!(Arc::ptr_eq(&dataset.scripted, &dataset.source));
        assert_ne!(dataset.state, scripted);
        assert_eq!(dataset.faults.len(), 1);
    }
}
