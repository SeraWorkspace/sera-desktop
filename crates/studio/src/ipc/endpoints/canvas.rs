use serde_json::{json, Value};

use sera_desktop_core::{
    canvas::{self, Card, Link, Shape, Source},
    process, Dataset, Process,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Grant, Role},
    Studio,
};

fn titled(step: &Process) -> String {
    let action = process::action(&step.action).map_or(step.action.as_str(), |a| a.title());
    let operator = process::operator(&step.operator).map_or("", |o| o.label());
    [action, step.column.as_str(), operator, step.value.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn source(dataset: &Dataset) -> Source {
    let (rows, columns) = dataset.table.shape();
    Source {
        dataset: dataset.id.0,
        name: dataset.name(),
        rows,
        columns,
        steps: dataset
            .scripts
            .iter()
            .map(|script| (script.name.clone(), script.enabled))
            .collect(),
        processes: dataset
            .processes
            .iter()
            .map(|step| (titled(step), step.enabled))
            .collect(),
        producer: dataset.producer.as_ref().map(|producer| {
            let notebook = producer
                .owner()
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            (notebook, producer.name().to_owned())
        }),
    }
}

fn shapes(_: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(Shape::all()
        .into_iter()
        .map(|shape| {
            let (w, h) = shape.size();
            json!({ "id": shape.id(), "title": shape.title(), "w": w, "h": h })
        })
        .collect())
}

fn lineage(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    let session = studio.session();
    let sources: Vec<Source> = session.datasets().iter().map(source).collect();
    let found = canvas::lineage(&sources);
    let tails: Value = sources
        .iter()
        .filter_map(|s| {
            canvas::tail(&found, s.dataset).map(|id| (s.dataset.to_string(), json!(id)))
        })
        .collect::<serde_json::Map<_, _>>()
        .into();
    Ok(json!({ "cards": found.cards, "links": found.links, "tails": tails }))
}

fn arrange(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let cards: Vec<Card> = arg(args, "cards")?;
    let links: Vec<Link> = arg::<Option<Vec<Link>>>(args, "links")?.unwrap_or_default();
    Ok(json!(canvas::arrange(cards, &links)))
}

inventory::submit! { Endpoint("canvas.shapes", shapes) }
inventory::submit! { Endpoint("canvas.lineage", lineage) }
inventory::submit! { Endpoint("canvas.arrange", arrange) }
inventory::submit! { Grant("canvas.lineage", Role::Viewer) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn the_lineage_of_an_open_dataset_reaches_its_last_process() {
        let studio = Studio::default();
        let opened = dispatch(&studio, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        let id = opened["id"].as_u64().unwrap();
        let step = json!({ "action": "keep_where", "enabled": true, "column": "region", "operator": "ne", "value": "North", "targets": [], "rows": [] });
        dispatch(
            &studio,
            "processes.set",
            &json!({ "id": id, "processes": [step] }),
        )
        .unwrap();
        let found = dispatch(&studio, "canvas.lineage", &Value::Null).unwrap();
        let root = format!("dataset:{id}");
        let last = format!("process:{id}:0");
        assert_eq!(found["cards"][0]["id"], root);
        assert_eq!(
            found["cards"][0]["rows"].as_u64().map(|r| r > 0),
            Some(true)
        );
        assert!(found["cards"][1]["title"]
            .as_str()
            .is_some_and(|t| t.contains("region") && t.contains("North")));
        assert_eq!(found["links"][0], json!([root, last]));
        assert_eq!(found["tails"][id.to_string()], last);
        let placed = dispatch(
            &studio,
            "canvas.arrange",
            &json!({ "cards": found["cards"], "links": found["links"] }),
        )
        .unwrap();
        assert!(placed[1]["x"].as_f64() > placed[0]["x"].as_f64());
        assert!(dispatch(&studio, "canvas.shapes", &Value::Null)
            .unwrap()
            .as_array()
            .is_some_and(|all| all.iter().any(|s| s["id"] == "chart")));
    }
}
