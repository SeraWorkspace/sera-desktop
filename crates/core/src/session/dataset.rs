use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    cache::Fingerprint,
    process::{self, Process},
    store::Table,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DatasetId(pub usize);

pub struct Dataset {
    pub id: DatasetId,
    pub path: PathBuf,
    pub section: Option<String>,
    pub fingerprint: Fingerprint,
    pub source: Arc<Table>,
    pub table: Arc<Table>,
    pub origin: Option<Arc<[u32]>>,
    pub processes: Vec<Process>,
    pub faults: Vec<(usize, String)>,
    pub state: Fingerprint,
}

impl Dataset {
    pub fn new(id: DatasetId, path: &Path, fingerprint: Fingerprint, table: Arc<Table>) -> Self {
        Self {
            id,
            path: path.to_owned(),
            section: None,
            fingerprint,
            source: table.clone(),
            table,
            origin: None,
            processes: Vec::new(),
            faults: Vec::new(),
            state: fingerprint,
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
        match &self.section {
            Some(section) => format!("{} › {section}", self.file()),
            None => self.file().to_owned(),
        }
    }

    pub fn key(&self) -> String {
        let path = self.path.to_string_lossy();
        match &self.section {
            Some(section) => format!("{path}#{section}"),
            None => path.into_owned(),
        }
    }

    pub fn process(&mut self, processes: Vec<Process>) {
        let outcome = process::apply(&self.source, &processes);
        self.table = outcome.table.map_or_else(|| self.source.clone(), Arc::new);
        self.origin = outcome.origin.map(Arc::from);
        self.faults = outcome.faults;
        let active: Vec<_> = processes.iter().filter(|p| p.enabled).collect();
        self.state = match active.is_empty() {
            true => self.fingerprint,
            false => self.fingerprint.combine(Fingerprint::of(&active)),
        };
        self.processes = processes;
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
}
