use std::time::Duration;

use serde_json::{json, Value};

use super::{http, Role};
use crate::Fault;

const SCHEME: &str = "sera://";
const CALL: Duration = Duration::from_secs(60);

#[derive(Clone, Debug)]
pub struct Link {
    pub address: String,
    secret: String,
    pub id: u64,
    pub name: String,
    pub host: String,
    pub role: Role,
}

pub enum Failure {
    Refused(String),
    Gone(String),
}

impl From<Failure> for Fault {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Refused(message) | Failure::Gone(message) => Fault::new(message),
        }
    }
}

pub fn parse(code: &str) -> Result<(String, String), Fault> {
    let trimmed = code.trim();
    let rest = trimmed.strip_prefix(SCHEME).unwrap_or(trimmed);
    rest.split_once('/')
        .map(|(address, token)| (address.to_owned(), token.trim_end_matches('/').to_owned()))
        .filter(|(address, token)| address.contains(':') && !token.is_empty())
        .ok_or_else(|| Fault::new("a join code looks like sera://192.168.1.20:47615/…"))
}

fn exchange(
    address: &str,
    path: &str,
    secret: Option<&str>,
    body: &Value,
    wait: Duration,
) -> Result<Value, Failure> {
    let (status, answer) = http::post(address, path, secret, body, wait)
        .map_err(|e| Failure::Gone(format!("the host cannot be reached ({e})")))?;
    let message = || {
        answer["error"]
            .as_str()
            .unwrap_or("the host refused")
            .to_owned()
    };
    match status {
        200 => Ok(answer),
        401 => Err(Failure::Gone(message())),
        _ => Err(Failure::Refused(message())),
    }
}

impl Link {
    pub fn join(code: &str, name: &str) -> Result<Self, Fault> {
        let (address, token) = parse(code)?;
        let answer = exchange(
            &address,
            "/join",
            None,
            &json!({ "token": token, "name": name }),
            CALL,
        )?;
        let field = |key: &str| answer[key].as_str().unwrap_or_default().to_owned();
        Ok(Self {
            secret: field("secret"),
            id: answer["id"].as_u64().unwrap_or_default(),
            name: field("name"),
            host: field("host"),
            role: serde_json::from_value(answer["role"].clone()).unwrap_or_default(),
            address,
        })
    }

    pub fn send(&self, path: &str, body: &Value, wait: Duration) -> Result<Value, Failure> {
        exchange(&self.address, path, Some(&self.secret), body, wait)
    }

    pub fn call(&self, endpoint: &str, args: &Value) -> Result<Value, Fault> {
        Ok(self.send(
            "/call",
            &json!({ "endpoint": endpoint, "args": args }),
            CALL,
        )?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_join_codes_with_or_without_the_scheme() {
        assert_eq!(
            parse(" sera://192.168.1.20:47615/abc/ ").unwrap(),
            ("192.168.1.20:47615".to_owned(), "abc".to_owned())
        );
        assert_eq!(parse("10.0.0.2:9/t").unwrap().0, "10.0.0.2:9");
        assert!(parse("sera://nothing").is_err());
        assert!(parse("host/").is_err());
    }
}
