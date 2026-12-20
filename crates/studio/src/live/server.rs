use std::{
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    time::Duration,
};

use serde_json::{json, Value};

use super::{
    http::{self, Request},
    with, Access, Grant, Role,
};
use crate::{ipc::dispatch_as, journal::Actor, Fault, Studio};

const CONNECTIONS: usize = 64;
const READ: Duration = Duration::from_secs(10);

pub struct Refusal(pub u16, pub String);

impl From<Fault> for Refusal {
    fn from(fault: Fault) -> Self {
        Self(400, fault.to_string())
    }
}

fn refuse(status: u16, message: &str) -> Refusal {
    Refusal(status, message.to_owned())
}

type Answer = fn(&Studio, &Request) -> Result<Value, Refusal>;

pub struct Route(pub &'static str, pub Answer);

inventory::collect!(Route);

impl Route {
    fn find(path: &str) -> Option<&'static Route> {
        inventory::iter::<Route>.into_iter().find(|r| r.0 == path)
    }
}

fn text<'a>(request: &'a Request, key: &str) -> &'a str {
    request.body[key].as_str().unwrap_or_default()
}

fn guest(studio: &Studio, request: &Request) -> Result<(Actor, Role), Refusal> {
    let secret = request
        .secret
        .as_deref()
        .ok_or_else(|| refuse(401, "join the session first"))?;
    let mut hosting = studio.live.hosting();
    let host = hosting
        .as_mut()
        .ok_or_else(|| refuse(401, "the host ended the session"))?;
    let guest = host
        .guest(secret)
        .ok_or_else(|| refuse(401, "you are not in this session any more"))?;
    Ok((guest.actor(), guest.role))
}

fn join(studio: &Studio, request: &Request) -> Result<Value, Refusal> {
    let mut hosting = studio.live.hosting();
    let host = hosting
        .as_mut()
        .ok_or_else(|| refuse(401, "the host ended the session"))?;
    let name = host.name.clone();
    let (guest, secret) = host
        .admit(text(request, "token"), text(request, "name"))
        .map_err(|fault| Refusal(403, fault.to_string()))?;
    let actor = guest.actor();
    let answer = json!({ "id": guest.id, "name": guest.name, "role": guest.role, "host": name, "secret": secret });
    drop(hosting);
    studio.live.notify();
    studio
        .journal
        .record(&actor, "live.join", &name)
        .map_err(Fault::from)?;
    Ok(answer)
}

fn call(studio: &Studio, request: &Request) -> Result<Value, Refusal> {
    let (actor, role) = guest(studio, request)?;
    let endpoint = text(request, "endpoint");
    let grant = Grant::find(endpoint)
        .ok_or_else(|| Refusal(403, format!("{endpoint} is not shared with guests")))?;
    if role < grant.role() {
        return Err(refuse(403, "your role in this session is read-only"));
    }
    Ok(dispatch_as(
        studio,
        &actor,
        endpoint,
        &request.body["args"],
    )?)
}

fn publish(studio: &Studio, request: &Request) -> Result<Value, Refusal> {
    let (actor, role) = guest(studio, request)?;
    if role < Role::Editor {
        return Err(refuse(403, "your role in this session is read-only"));
    }
    studio.live.publish(actor.id, request.body["view"].clone());
    Ok(json!(true))
}

fn poll(studio: &Studio, request: &Request) -> Result<Value, Refusal> {
    let (actor, _) = guest(studio, request)?;
    let since = request.body["since"].as_u64().unwrap_or(0);
    studio
        .live
        .wait(&studio.journal, actor.id, since)
        .ok_or_else(|| refuse(401, "you are not in this session any more"))
}

fn leave(studio: &Studio, request: &Request) -> Result<Value, Refusal> {
    let (actor, _) = guest(studio, request)?;
    let host = studio.live.dismiss(actor.id).unwrap_or_default();
    studio
        .journal
        .record(&actor, "live.leave", &host)
        .map_err(Fault::from)?;
    Ok(json!(true))
}

inventory::submit! { Route("/join", join) }
inventory::submit! { Route("/call", call) }
inventory::submit! { Route("/publish", publish) }
inventory::submit! { Route("/poll", poll) }
inventory::submit! { Route("/leave", leave) }

fn answer(stream: &TcpStream, access: &Access) {
    let _ = stream.set_read_timeout(Some(READ));
    let _ = stream.set_write_timeout(Some(READ));
    let outcome = http::read(stream)
        .map_err(|e| Refusal(400, e.to_string()))
        .and_then(|request| {
            let route = Route::find(&request.path).ok_or_else(|| refuse(404, "no such route"))?;
            with(access, |studio| (route.1)(studio, &request))
                .unwrap_or_else(|| Err(refuse(503, "the host is closing")))
        });
    let (status, body) = match outcome {
        Ok(value) => (200, value),
        Err(Refusal(status, message)) => (status, json!({ "error": message })),
    };
    let _ = http::reply(stream, status, &body);
}

pub fn serve(listener: TcpListener, access: Access, stop: Arc<AtomicBool>) {
    let open = Arc::new(AtomicUsize::new(0));
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        if open.load(Ordering::SeqCst) >= CONNECTIONS {
            let _ = http::reply(&stream, 503, &json!({ "error": "the host is busy" }));
            continue;
        }
        open.fetch_add(1, Ordering::SeqCst);
        let (access, open) = (access.clone(), open.clone());
        std::thread::spawn(move || {
            answer(&stream, &access);
            open.fetch_sub(1, Ordering::SeqCst);
        });
    }
}
