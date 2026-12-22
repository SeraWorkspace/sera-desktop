use std::{path::PathBuf, sync::Arc};

use serde_json::{json, Value};

use sera_desktop_core::{
    code::{self, script, Dialect, Grammar},
    Process, Table,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    studio::dataset,
    Studio,
};

pub(super) struct Recipe(PathBuf, Option<String>, Arc<Table>, Vec<Process>);

impl Recipe {
    pub(super) fn take(studio: &Studio, args: &Value) -> Result<Self, Fault> {
        let session = studio.session();
        let dataset = dataset(&session, arg(args, "id")?)?;
        Ok(Self(
            dataset.path.clone(),
            dataset.section.clone(),
            dataset.scripted.clone(),
            dataset.processes.clone(),
        ))
    }

    pub(super) fn steps(&self, grammar: &Grammar) -> Vec<String> {
        grammar.processes(&self.2, &self.3)
    }

    pub(super) fn write(&self, dialect: &Dialect, body: Vec<String>) -> String {
        script(dialect, &self.0, self.1.as_deref(), body)
    }
}

pub(super) fn dialect(args: &Value) -> Result<&'static Dialect, Fault> {
    let wanted: String = arg(args, "dialect")?;
    code::find(&wanted).ok_or_else(|| Fault::new(format!("unknown dialect {wanted}")))
}

fn processes(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let dialect = dialect(args)?;
    let recipe = Recipe::take(studio, args)?;
    let steps = recipe.steps(dialect.grammar());
    let count = steps.len();
    let body = [steps, vec!["print(df)".to_owned()]].concat();
    Ok(json!({ "code": recipe.write(dialect, body), "steps": count }))
}

inventory::submit! { Endpoint("code.processes", processes) }
inventory::submit! { Grant("code.processes", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn follows_the_processes_of_the_dataset() {
        let dir = std::env::temp_dir().join(format!("sera-code-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sales.csv");
        std::fs::write(&path, "region,sales\nNorth,3\nSouth,5\n").unwrap();
        let studio = Studio::default();
        let id =
            dispatch(&studio, "datasets.open", &json!({ "path": path })).unwrap()["id"].clone();
        let code = |dialect: &str| {
            dispatch(
                &studio,
                "code.processes",
                &json!({ "id": id, "dialect": dialect }),
            )
            .unwrap()
        };
        assert_eq!(code("pandas")["steps"], json!(0));
        let step = json!({ "action": "keep_where", "enabled": true, "column": "sales", "operator": "gt", "value": "4", "targets": [], "rows": [] });
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [step] }),
        )
        .unwrap();
        let pandas = code("pandas");
        assert_eq!(pandas["steps"], json!(3));
        assert!(pandas["code"]
            .as_str()
            .unwrap()
            .contains(r#"(df["sales"] > 4.0)"#));
        assert!(code("polars")["code"]
            .as_str()
            .unwrap()
            .ends_with("print(df)\n"));
        assert!(dispatch(
            &studio,
            "code.processes",
            &json!({ "id": id, "dialect": "sas" })
        )
        .is_err());
    }
}
