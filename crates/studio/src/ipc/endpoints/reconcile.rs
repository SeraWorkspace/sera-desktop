use std::{io::BufWriter, path::PathBuf, sync::Arc, time::Instant};

use serde_json::{json, Value};

use sera_desktop_core::{
    reconcile::{self, Plan, Report, Side, Status},
    store::Cell,
    Fingerprint, Table,
};

use super::combine::written;
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

const SHOWN: usize = 200;
const PARTS: usize = 200;

struct Request {
    names: [String; 2],
    tables: [Arc<Table>; 2],
    states: [String; 2],
}

impl Request {
    fn read(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let session = studio.session();
        let left = dataset(&session, arg(args, "left")?)?;
        let right = dataset(&session, arg(args, "right")?)?;

        Ok(Self {
            names: [left.name(), right.name()],
            tables: [left.table.clone(), right.table.clone()],
            states: [left.state.to_string(), right.state.to_string()],
        })
    }

    fn tables(&self) -> [&Table; 2] {
        [&self.tables[0], &self.tables[1]]
    }

    fn titles(&self) -> [&str; 2] {
        match self.names[0] == self.names[1] {
            true => ["left", "right"],
            false => [&self.names[0], &self.names[1]],
        }
    }

    fn run(&self, args: &Value) -> Result<Report, Fault> {
        let plan: Plan = arg(args, "plan")?;
        let [left, right] = self.tables();
        let [first, second] = self.titles();

        reconcile::reconcile((first, left), (second, right), &plan).map_err(Fault::new)
    }
}

fn shown(table: &Table) -> Value {
    let row =
        |at: usize| -> Vec<String> { table.row(at).map(|cell: Cell| cell.to_string()).collect() };

    json!({
        "columns": table.names(),
        "rows": (0..table.shape().0).map(row).collect::<Vec<_>>(),
    })
}

fn side(name: &str, side: &Side) -> Value {
    json!({
        "name": name,
        "rows": side.rows,
        "keys": side.keys,
        "repeated": side.repeated,
        "unkeyed": side.unkeyed,
        "empty": side.empty,
    })
}

fn listed(request: &Request, report: &Report, status: Status) -> Value {
    let table = reconcile::listing(report, request.tables(), request.titles(), &[status], SHOWN);
    let mut value = shown(&table);

    value["count"] = json!(report.count(status));

    value
}

fn suggest(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let [left, right] = request.tables();
    let numbers = |table: &Table| -> Vec<String> {
        table
            .columns()
            .filter(|(_, column)| column.numbers().is_some())
            .map(|(name, _)| name.to_owned())
            .collect()
    };

    Ok(json!({
        "suggestion": reconcile::suggest(left, right),
        "columns": [left.names(), right.names()],
        "numbers": [numbers(left), numbers(right)],
    }))
}

fn run(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let started = Instant::now();
    let report = request.run(args)?;
    let took = started.elapsed().as_secs_f64() * 1000.0;
    let [left, right] = request.titles();
    let groups: Vec<Value> = report
        .groups
        .iter()
        .map(|group| json!({ "count": group.len(), "parts": &group[..group.len().min(PARTS)] }))
        .collect();

    Ok(json!({
        "agrees": report.agrees(),
        "agreed": report.count(Status::Agrees),
        "sides": [side(left, &report.left), side(right, &report.right)],
        "totals": report.totals,
        "groups": groups,
        "differs": listed(&request, &report, Status::Differs),
        "left": listed(&request, &report, Status::Left),
        "right": listed(&request, &report, Status::Right),
        "took": took,
    }))
}

fn export(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let path: PathBuf = arg(args, "path")?;
    let report = request.run(args)?;
    let unwritten = |error: std::io::Error| {
        Fault::new(format!(
            "{} could not be written, close it if it is open in Excel or choose another place: {error}",
            path.display()
        ))
    };

    let file = std::fs::File::create(&path).map_err(unwritten)?;
    let mut out = BufWriter::new(file);

    reconcile::export(&report, request.tables(), request.titles(), &mut out).map_err(unwritten)?;
    std::io::Write::flush(&mut out).map_err(unwritten)?;

    Ok(json!({ "path": path, "name": path.file_name().map(|n| n.to_string_lossy()) }))
}

fn save(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let request = Request::read(studio, args)?;
    let report = request.run(args)?;
    let table = reconcile::listing(
        &report,
        request.tables(),
        request.titles(),
        &Status::BROKEN,
        usize::MAX,
    );
    let stamp = Fingerprint::of(&(&request.states, args["plan"].to_string())).to_string();
    let name = format!("{} mismatches", request.names[0]);
    let opened = written(studio, &name, &stamp, &table)?;

    Ok(json!({ "dataset": opened, "name": opened["name"] }))
}

inventory::submit! { Endpoint("reconcile.suggest", suggest) }
inventory::submit! { Endpoint("reconcile.run", run) }
inventory::submit! { Endpoint("reconcile.export", export) }
inventory::submit! { Endpoint("reconcile.save", save) }

inventory::submit! { Grant("reconcile.suggest", Role::Viewer) }
inventory::submit! { Grant("reconcile.run", Role::Viewer) }

inventory::submit! { Trace("reconcile.save", "dataset.open", Source::Result("/name")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn two_open_files_are_reconciled_exported_and_saved() {
        let dir = std::env::temp_dir().join(format!("sera-reconcile-ipc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("erp.csv"),
            "invoice,region,amount\nA1,North,10\nA2,South,20\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("bank.csv"),
            "invoice,region,amount\nA1,North,10\nA3,South,5\n",
        )
        .unwrap();

        let studio = Studio::default();

        studio.settings.attach(&dir.join("settings.json"));

        let open = |name: &str| {
            dispatch(&studio, "datasets.open", &json!({ "path": dir.join(name) })).unwrap()["id"]
                .clone()
        };
        let sides = json!({ "left": open("erp.csv"), "right": open("bank.csv") });
        let found = dispatch(&studio, "reconcile.suggest", &sides).unwrap();

        assert_eq!(found["suggestion"]["keys"], json!([["invoice", "invoice"]]));

        let mut ask = sides.clone();

        ask["plan"] = found["suggestion"].clone();

        let report = dispatch(&studio, "reconcile.run", &ask).unwrap();

        assert_eq!(report["agrees"], json!(false));
        assert_eq!(report["agreed"], json!(1));
        assert_eq!(report["left"]["count"], json!(1));
        assert_eq!(
            report["sides"][0]["empty"],
            json!([{ "column": "amount", "count": 0 }])
        );
        assert_eq!(report["right"]["rows"][0][1], json!("A3"));
        assert_eq!(report["groups"][0]["parts"][0]["label"], json!("South"));

        ask["path"] = json!(dir.join("mismatches.xlsx"));

        let written = dispatch(&studio, "reconcile.export", &ask).unwrap();

        assert_eq!(written["name"], json!("mismatches.xlsx"));

        let saved = dispatch(&studio, "reconcile.save", &ask).unwrap();

        assert_eq!(saved["dataset"]["rows"], json!(2));

        ask["path"] = json!(dir.join("absent").join("mismatches.xlsx"));

        let refused = dispatch(&studio, "reconcile.export", &ask).err().unwrap();

        assert!(refused.to_string().contains("choose another place"));

        let _ = std::fs::remove_dir_all(dir);
    }
}
