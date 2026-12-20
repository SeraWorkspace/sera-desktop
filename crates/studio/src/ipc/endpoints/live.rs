use std::time::Duration;

use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    live::{Failure, Role, HOST},
    Studio,
};

const POLL: Duration = Duration::from_secs(35);
const SCOPE: &str = "network";

fn status(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    Ok(studio.live.status())
}

fn host(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let name: String = arg(args, "name")?;
    let role: Role = arg(args, "role").unwrap_or_default();
    let scope = arg::<String>(args, "scope").unwrap_or_else(|_| SCOPE.to_owned());
    let actor = studio.live.start(&name, role, &scope)?;
    let status = studio.live.status();
    studio.journal.record(
        &actor,
        "live.host",
        status["address"].as_str().unwrap_or_default(),
    )?;
    Ok(status)
}

fn join(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let link = studio
        .live
        .join(&arg::<String>(args, "code")?, &arg::<String>(args, "name")?)?;
    studio
        .journal
        .record(&studio.actor(), "live.join", &link.host)?;
    Ok(studio.live.status())
}

fn stop(studio: &Studio, _: &Value) -> Result<Value, Fault> {
    if let Some(actor) = studio.live.stop() {
        studio.journal.record(&actor, "live.stop", "")?;
    }
    if let Some(link) = studio.live.unlink() {
        let _ = link.send("/leave", &Value::Null, POLL);
        studio
            .journal
            .record(&studio.actor(), "live.leave", &link.host)?;
    }
    Ok(studio.live.status())
}

fn publish(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let view = args.get("view").cloned().unwrap_or(Value::Null);
    match studio.live.link() {
        Some(link) => Ok(link.send("/publish", &json!({ "view": view }), POLL)?),
        None => {
            studio.live.publish(HOST, view);
            Ok(json!(true))
        }
    }
}

fn ended(reason: &str) -> Value {
    json!({ "ended": true, "reason": reason })
}

fn poll(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let since: u64 = arg(args, "since").unwrap_or(0);
    let Some(link) = studio.live.link() else {
        return Ok(studio
            .live
            .wait(&studio.journal, HOST, since)
            .unwrap_or_else(|| ended("the session has ended")));
    };
    match link.send("/poll", &json!({ "since": since }), POLL) {
        Ok(snapshot) => Ok(snapshot),
        Err(Failure::Refused(message)) => Err(Fault::new(message)),
        Err(Failure::Gone(message)) => {
            studio.live.unlink();
            studio
                .journal
                .record(&studio.actor(), "live.leave", &link.host)?;
            Ok(ended(&message))
        }
    }
}

fn hosted<T>(found: Option<T>) -> Result<T, Fault> {
    found.ok_or_else(|| Fault::new("no such guest in the session you host"))
}

fn role(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let role: Role = arg(args, "role")?;
    let guest = hosted(studio.live.assign(arg(args, "id")?, role))?;
    studio.journal.record(
        &studio.actor(),
        "live.role",
        &format!("{} → {}", guest.name, role.title()),
    )?;
    Ok(studio.live.status())
}

fn kick(studio: &Studio, args: &Value) -> Result<Value, Fault> {
    let guest = hosted(studio.live.kick(arg(args, "id")?)?)?;
    studio
        .journal
        .record(&studio.actor(), "live.kick", &guest.name)?;
    Ok(studio.live.status())
}

inventory::submit! { Endpoint("live.status", status) }
inventory::submit! { Endpoint("live.host", host) }
inventory::submit! { Endpoint("live.join", join) }
inventory::submit! { Endpoint("live.stop", stop) }
inventory::submit! { Endpoint("live.publish", publish) }
inventory::submit! { Endpoint("live.poll", poll) }
inventory::submit! { Endpoint("live.role", role) }
inventory::submit! { Endpoint("live.kick", kick) }

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{ipc::dispatch, live::Live};

    fn window() -> &'static Studio {
        let studio: &'static Studio = Box::leak(Box::default());
        studio.live.bind(Arc::new(move |run| run(studio)));
        studio
    }

    fn kinds(studio: &Studio) -> Vec<(String, String)> {
        studio
            .journal
            .entries()
            .iter()
            .map(|e| {
                (
                    e["actor"].as_str().unwrap().to_owned(),
                    e["kind"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn a_guest_sees_the_host_data_within_its_role() {
        let (host, guest) = (window(), window());
        let sample = dispatch(host, "samples.open", &json!({ "id": "retail_sales" })).unwrap();
        assert!(dispatch(guest, "live.poll", &json!({})).unwrap()["ended"]
            .as_bool()
            .unwrap());
        let hosted = dispatch(
            host,
            "live.host",
            &json!({ "name": "Ada", "role": "viewer", "scope": "local" }),
        )
        .unwrap();
        assert_eq!(hosted["mode"], json!("host"));
        let code = hosted["code"].as_str().unwrap().to_owned();
        assert!(code.starts_with("sera://127.0.0.1:"));
        assert!(dispatch(
            guest,
            "live.join",
            &json!({ "code": "sera://127.0.0.1:1/x", "name": "Bob" })
        )
        .is_err());
        let wrong = code.replace(code.rsplit('/').next().unwrap(), "0123");
        assert!(dispatch(guest, "live.join", &json!({ "code": wrong, "name": "Bob" })).is_err());

        let joined = dispatch(guest, "live.join", &json!({ "code": code, "name": "Bob" })).unwrap();
        assert_eq!(
            (
                joined["mode"].clone(),
                joined["host"].clone(),
                joined["role"].clone()
            ),
            (json!("guest"), json!("Ada"), json!("viewer"))
        );
        let me = joined["me"].as_u64().unwrap();
        let listed = Live::route(guest, "datasets.list", &Value::Null).unwrap();
        assert_eq!(listed[0]["name"], sample["name"]);
        let rows = Live::route(
            guest,
            "table.rows",
            &json!({ "id": sample["id"], "start": 0, "count": 3 }),
        )
        .unwrap();
        assert!(!rows.to_string().is_empty());
        assert!(
            Live::route(guest, "datasets.open", &json!({ "path": "C:/secret.csv" }))
                .unwrap_err()
                .to_string()
                .contains("leave")
        );
        assert!(Live::route(guest, "settings.get", &Value::Null).is_ok());
        let keep = json!({ "id": sample["id"], "processes": [{ "action": "keep_where", "column": "units", "operator": "gt", "value": "1000" }] });
        assert!(Live::route(guest, "processes.set", &keep)
            .unwrap_err()
            .to_string()
            .contains("read-only"));
        assert!(dispatch(guest, "live.publish", &json!({ "view": { "active": 1 } })).is_err());

        let before = dispatch(guest, "live.poll", &json!({ "since": 0 })).unwrap();
        let seq = before["seq"].as_u64().unwrap();
        assert_eq!(before["participants"].as_array().unwrap().len(), 2);
        dispatch(host, "live.role", &json!({ "id": me, "role": "editor" })).unwrap();
        let changed = Live::route(guest, "processes.set", &keep).unwrap();
        Live::route(
            guest,
            "journal.record",
            &json!({ "kind": "chart.change", "detail": "pie" }),
        )
        .unwrap();
        assert!(changed["dataset"]["rows"].as_u64().unwrap() < sample["rows"].as_u64().unwrap());
        let after = dispatch(guest, "live.poll", &json!({ "since": seq })).unwrap();
        assert_eq!(after["data"]["by"], json!(me));
        dispatch(
            guest,
            "live.publish",
            &json!({ "view": { "active": sample["id"], "mode": "chart" } }),
        )
        .unwrap();
        let seen = dispatch(host, "live.poll", &json!({ "since": after["seq"] })).unwrap();
        assert_eq!(seen["view"]["by"], json!(me));
        assert_eq!(seen["view"]["value"]["mode"], json!("chart"));

        dispatch(host, "live.kick", &json!({ "id": me })).unwrap();
        let kicked = dispatch(guest, "live.poll", &json!({ "since": 0 })).unwrap();
        assert_eq!(kicked["ended"], json!(true));
        assert_eq!(
            dispatch(guest, "live.status", &Value::Null).unwrap()["mode"],
            json!("off")
        );

        assert!(dispatch(guest, "live.join", &json!({ "code": code, "name": "Bob" })).is_err());
        let code = dispatch(host, "live.status", &Value::Null).unwrap()["code"]
            .as_str()
            .unwrap()
            .to_owned();
        let again = dispatch(guest, "live.join", &json!({ "code": code, "name": "Bob" })).unwrap();
        assert_eq!(again["role"], json!("viewer"));
        dispatch(host, "live.stop", &Value::Null).unwrap();
        assert_eq!(
            dispatch(guest, "live.poll", &json!({ "since": 0 })).unwrap()["ended"],
            json!(true)
        );

        let host_log = kinds(host);
        for wanted in [
            ("Ada", "live.host"),
            ("Bob", "live.join"),
            ("Ada", "live.role"),
            ("Bob", "processes.change"),
            ("Bob", "chart.change"),
            ("Ada", "live.kick"),
            ("Ada", "live.stop"),
        ] {
            assert!(
                host_log.contains(&(wanted.0.to_owned(), wanted.1.to_owned())),
                "{wanted:?} missing from {host_log:?}"
            );
        }
        let guest_log = kinds(guest);
        assert!(guest_log.iter().filter(|(_, k)| k == "live.join").count() == 2);
        assert!(guest_log.iter().any(|(_, k)| k == "live.leave"));
    }
}
