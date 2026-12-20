use std::{
    sync::{atomic::AtomicBool, Arc},
    time::{Duration, Instant},
};

use serde_json::{json, Value};

use super::{
    token::{same, secret},
    Role,
};
use crate::{journal::Actor, Fault};

const GUESTS: usize = 16;
const NAME: usize = 40;
pub const HOST: u64 = 0;
pub const IDLE: Duration = Duration::from_secs(45);

pub struct Guest {
    pub id: u64,
    pub name: String,
    pub role: Role,
    secret: String,
    seen: Instant,
}

impl Guest {
    pub fn actor(&self) -> Actor {
        Actor::guest(self.id, &self.name)
    }

    fn json(&self) -> Value {
        json!({ "id": self.id, "name": self.name, "role": self.role, "host": false })
    }
}

#[derive(Default)]
struct Mark {
    seq: u64,
    by: u64,
    value: Value,
}

impl Mark {
    fn json(&self) -> Value {
        json!({ "seq": self.seq, "by": self.by, "value": self.value })
    }
}

pub struct Host {
    pub name: String,
    pub role: Role,
    pub address: String,
    pub stop: Arc<AtomicBool>,
    token: String,
    guests: Vec<Guest>,
    issued: u64,
    pub seq: u64,
    view: Mark,
    data: Mark,
}

pub fn named(name: &str) -> Result<String, Fault> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME)
        .collect();
    match name.is_empty() {
        true => Err(Fault::new("pick a name others will see")),
        false => Ok(name),
    }
}

impl Host {
    pub fn new(name: &str, role: Role, address: String) -> Result<Self, Fault> {
        Ok(Self {
            name: named(name)?,
            role,
            address,
            stop: Arc::new(AtomicBool::new(false)),
            token: secret()?,
            guests: Vec::new(),
            issued: HOST,
            seq: 1,
            view: Mark::default(),
            data: Mark::default(),
        })
    }

    pub fn code(&self) -> String {
        format!("sera://{}/{}", self.address, self.token)
    }

    pub fn actor(&self) -> Actor {
        Actor::host(&self.name)
    }

    fn bump(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    pub fn admit(&mut self, token: &str, name: &str) -> Result<(&Guest, String), Fault> {
        if !same(token, &self.token) {
            return Err(Fault::new("this join code is not valid any more"));
        }
        if self.guests.len() >= GUESTS {
            return Err(Fault::new("this session is full"));
        }
        let name = named(name)?;
        let secret = secret()?;
        self.issued += 1;
        self.guests.push(Guest {
            id: self.issued,
            name,
            role: self.role,
            secret: secret.clone(),
            seen: Instant::now(),
        });
        self.bump();
        Ok((
            self.guests.last().expect("a guest was just admitted"),
            secret,
        ))
    }

    pub fn guest(&mut self, secret: &str) -> Option<&Guest> {
        let guest = self.guests.iter_mut().find(|g| same(&g.secret, secret))?;
        guest.seen = Instant::now();
        Some(guest)
    }

    pub fn present(&self, id: u64) -> bool {
        id == HOST || self.guests.iter().any(|g| g.id == id)
    }

    pub fn remove(&mut self, id: u64) -> Option<Guest> {
        let at = self.guests.iter().position(|g| g.id == id)?;
        self.bump();
        Some(self.guests.remove(at))
    }

    pub fn expel(&mut self, id: u64) -> Result<Option<Guest>, Fault> {
        let guest = self.remove(id);
        if guest.is_some() {
            self.token = secret()?;
        }
        Ok(guest)
    }

    pub fn assign(&mut self, id: u64, role: Role) -> Option<&Guest> {
        let at = self.guests.iter().position(|g| g.id == id)?;
        self.guests[at].role = role;
        self.bump();
        Some(&self.guests[at])
    }

    pub fn reap(&mut self) -> Vec<Guest> {
        let (gone, kept) = std::mem::take(&mut self.guests)
            .into_iter()
            .partition(|g| g.seen.elapsed() > IDLE);
        self.guests = kept;
        let gone: Vec<Guest> = gone;
        if !gone.is_empty() {
            self.bump();
        }
        gone
    }

    pub fn publish(&mut self, by: u64, view: Value) {
        let seq = self.bump();
        self.view = Mark {
            seq,
            by,
            value: view,
        };
    }

    pub fn changed(&mut self, by: u64, endpoint: &str) {
        let seq = self.bump();
        self.data = Mark {
            seq,
            by,
            value: json!(endpoint),
        };
    }

    pub fn participants(&self) -> Value {
        std::iter::once(
            json!({ "id": HOST, "name": self.name, "role": Role::Editor, "host": true }),
        )
        .chain(self.guests.iter().map(Guest::json))
        .collect()
    }

    pub fn snapshot(&self) -> Value {
        json!({
            "seq": self.seq,
            "host": self.name,
            "view": self.view.json(),
            "data": self.data.json(),
            "participants": self.participants(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admits_with_the_token_only_and_tracks_changes() {
        let mut host = Host::new("  Ada\n", Role::Viewer, "10.0.0.2:47615".into()).unwrap();
        assert_eq!(host.name, "Ada");
        let token = host.code().rsplit('/').next().unwrap().to_owned();
        assert!(host.admit("nope", "Bob").is_err());
        assert!(host.admit(&token, "   ").is_err());
        let (bob, secret) = host.admit(&token, "Bob").unwrap();
        let bob = bob.id;
        assert_eq!(
            host.guest(&secret).map(|g| (g.id, g.role)),
            Some((bob, Role::Viewer))
        );
        assert!(host.guest("x").is_none());
        let before = host.seq;
        host.publish(HOST, json!({ "active": 3 }));
        host.changed(bob, "processes.set");
        assert_eq!(host.seq, before + 2);
        let snapshot = host.snapshot();
        assert_eq!(snapshot["view"]["value"]["active"], json!(3));
        assert_eq!(snapshot["data"]["by"], json!(bob));
        assert_eq!(snapshot["participants"].as_array().unwrap().len(), 2);
        assert_eq!(
            host.assign(bob, Role::Editor).map(|g| g.role),
            Some(Role::Editor)
        );
        assert!(host.expel(bob).unwrap().is_some());
        assert!(!host.present(bob) && host.present(HOST));
        assert!(host.guest(&secret).is_none());
        assert!(host.admit(&token, "Bob").is_err());
        assert!(host.expel(bob).unwrap().is_none());
    }
}
