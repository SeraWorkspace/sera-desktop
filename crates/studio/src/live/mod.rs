mod host;
pub(crate) mod http;
mod link;
mod role;
mod server;
pub(crate) mod token;

use std::{
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket},
    path::Path,
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use serde_json::{json, Value};

pub use host::HOST;
pub use link::{Failure, Link};
pub use role::{Grant, Role};

use crate::{
    ipc::dispatch,
    journal::{Actor, Journal},
    Fault, Studio,
};
use host::Host;

pub type Access = Arc<dyn Fn(&mut dyn FnMut(&Studio)) + Send + Sync>;

const PORT: u16 = 47615;
const SCOPES: [(&str, Ipv4Addr); 2] = [
    ("network", Ipv4Addr::UNSPECIFIED),
    ("local", Ipv4Addr::LOCALHOST),
];
const WAIT: Duration = Duration::from_secs(20);
const WAKE: Duration = Duration::from_secs(1);
const PROBE: (&str, u16) = ("192.0.2.1", 9);
const CHANGES: [&str; 7] = [
    "dataset.open",
    "dataset.close",
    "dataset.reload",
    "processes.change",
    "scripts.change",
    "scripts.run",
    "project.open",
];
const OWN: [&str; 9] = [
    "datasets.open",
    "datasets.paste",
    "datasets.close",
    "project.open",
    "project.save",
    "recovery.restore",
    "python.run",
    "timeline.restore",
    "timeline.branch",
];

pub fn with<T>(access: &Access, run: impl FnOnce(&Studio) -> T) -> Option<T> {
    let mut run = Some(run);
    let mut out = None;
    access(&mut |studio| out = run.take().map(|run| run(studio)));
    out
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn lan() -> IpAddr {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect(PROBE)?;
            socket.local_addr()
        })
        .map(|address| address.ip())
        .ok()
        .filter(|ip| !ip.is_unspecified())
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
}

#[derive(Default)]
pub struct Live {
    access: Mutex<Option<Access>>,
    host: Mutex<Option<Host>>,
    woken: Condvar,
    link: Mutex<Option<Link>>,
}

impl Live {
    pub fn bind(&self, access: Access) {
        *lock(&self.access) = Some(access);
    }

    pub(crate) fn hosting(&self) -> MutexGuard<'_, Option<Host>> {
        lock(&self.host)
    }

    pub fn link(&self) -> Option<Link> {
        lock(&self.link).clone()
    }

    pub fn notify(&self) {
        self.woken.notify_all();
    }

    pub fn actor(&self) -> Option<Actor> {
        self.hosting().as_ref().map(Host::actor)
    }

    pub fn start(&self, name: &str, role: Role, scope: &str) -> Result<Actor, Fault> {
        let interface = SCOPES
            .iter()
            .find(|(id, _)| *id == scope)
            .map(|(_, ip)| *ip)
            .ok_or_else(|| Fault::new(format!("no hosting scope named {scope}")))?;
        if self.link().is_some() {
            return Err(Fault::new(
                "leave the session you joined before hosting one",
            ));
        }
        let mut hosting = self.hosting();
        if hosting.is_some() {
            return Err(Fault::new("this session is already hosted"));
        }
        let access = lock(&self.access)
            .clone()
            .ok_or_else(|| Fault::new("hosting is only available in the studio window"))?;
        let listener =
            TcpListener::bind((interface, PORT)).or_else(|_| TcpListener::bind((interface, 0)))?;
        let port = listener.local_addr()?.port();
        let ip = match interface.is_unspecified() {
            true => lan(),
            false => IpAddr::V4(interface),
        };
        let host = Host::new(name, role, format!("{ip}:{port}"))?;
        let stop = host.stop.clone();
        let actor = host.actor();
        std::thread::spawn(move || server::serve(listener, access, stop));
        *hosting = Some(host);
        Ok(actor)
    }

    pub fn stop(&self) -> Option<Actor> {
        let host = self.hosting().take()?;
        host.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        self.notify();
        let port = host.address.rsplit(':').next().and_then(|p| p.parse().ok());
        if let Some(port) = port {
            let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), WAKE);
        }
        Some(host.actor())
    }

    pub fn dismiss(&self, id: u64) -> Option<String> {
        let mut hosting = self.hosting();
        let host = hosting.as_mut()?;
        host.remove(id)?;
        let name = host.name.clone();
        drop(hosting);
        self.notify();
        Some(name)
    }

    pub fn kick(&self, id: u64) -> Result<Option<Actor>, Fault> {
        let guest = match self.hosting().as_mut() {
            Some(host) => host.expel(id)?,
            None => None,
        };
        self.notify();
        Ok(guest.as_ref().map(host::Guest::actor))
    }

    pub fn assign(&self, id: u64, role: Role) -> Option<Actor> {
        let actor = self.hosting().as_mut()?.assign(id, role)?.actor();
        self.notify();
        Some(actor)
    }

    pub fn publish(&self, by: u64, view: Value) {
        if let Some(host) = self.hosting().as_mut() {
            host.publish(by, view);
        }
        self.notify();
    }

    pub fn changed(&self, actor: &Actor, kind: &str) {
        if !CHANGES.contains(&kind) {
            return;
        }
        if let Some(host) = self.hosting().as_mut() {
            host.changed(actor.id, kind);
        }
        self.notify();
    }

    pub fn edited(&self, actor: &Actor, notebook: &Path) {
        if let Some(host) = self.hosting().as_mut() {
            host.edited(&notebook.display().to_string(), actor.id);
        }
        self.notify();
    }

    pub fn point(&self, actor: &Actor, notebook: &Path, cell: Option<usize>) {
        if let Some(host) = self.hosting().as_mut() {
            host.point(&notebook.display().to_string(), actor, cell);
        }
        self.notify();
    }

    pub fn wait(&self, journal: &Journal, me: u64, since: u64) -> Option<Value> {
        let (mut hosting, _) = self
            .woken
            .wait_timeout_while(self.hosting(), WAIT, |host| {
                host.as_ref()
                    .is_some_and(|h| h.seq <= since && h.present(me))
            })
            .unwrap_or_else(PoisonError::into_inner);
        let host = hosting.as_mut()?;
        let gone = host.reap();
        let snapshot = host.present(me).then(|| host.snapshot());
        let name = host.name.clone();
        drop(hosting);
        gone.iter().for_each(|guest| {
            let _ = journal.record(&guest.actor(), "live.leave", &name);
        });
        snapshot
    }

    pub fn join(&self, code: &str, name: &str) -> Result<Link, Fault> {
        if self.hosting().is_some() {
            return Err(Fault::new("stop hosting before joining another session"));
        }
        let link = Link::join(code, &host::named(name)?)?;
        *lock(&self.link) = Some(link.clone());
        Ok(link)
    }

    pub fn unlink(&self) -> Option<Link> {
        lock(&self.link).take()
    }

    pub fn status(&self) -> Value {
        if let Some(host) = self.hosting().as_ref() {
            return json!({
                "mode": "host",
                "name": host.name,
                "role": host.role,
                "code": host.code(),
                "address": host.address,
                "me": HOST,
                "participants": host.participants(),
            });
        }
        match self.link() {
            Some(link) => json!({
                "mode": "guest",
                "name": link.name,
                "host": link.host,
                "role": link.role,
                "address": link.address,
                "me": link.id,
            }),
            None => json!({ "mode": "off", "name": Actor::user() }),
        }
    }

    pub fn route(studio: &Studio, endpoint: &str, args: &Value) -> Result<Value, Fault> {
        match studio.live.link() {
            Some(link) if Grant::find(endpoint).is_some() => link.call(endpoint, args),
            Some(_) if OWN.contains(&endpoint) => Err(Fault::new(
                "you are in someone else's session, leave it to open your own files",
            )),
            _ => dispatch(studio, endpoint, args),
        }
    }
}
