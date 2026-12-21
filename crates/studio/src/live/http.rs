use std::{
    io::{self, BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

use serde_json::Value;

const HEAD: u64 = 16 * 1024;
const ASKED: usize = 1024 * 1024;
const ANSWERED: usize = 32 * 1024 * 1024;
const CONNECT: Duration = Duration::from_secs(5);
const BEARER: &str = "Bearer ";

const REASONS: &[(u16, &str)] = &[
    (200, "OK"),
    (400, "Bad Request"),
    (401, "Unauthorized"),
    (403, "Forbidden"),
    (404, "Not Found"),
    (409, "Conflict"),
    (503, "Service Unavailable"),
];

pub struct Request {
    pub method: String,
    pub path: String,
    pub secret: Option<String>,
    pub body: Value,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn lines(reader: &mut impl BufRead) -> io::Result<Vec<String>> {
    let mut lines = Vec::new();
    let mut left = HEAD;
    loop {
        let mut line = String::new();
        let read = reader.by_ref().take(left).read_line(&mut line)? as u64;
        left = left
            .checked_sub(read)
            .filter(|left| *left > 0)
            .ok_or_else(|| invalid("the request head is too large"))?;
        let line = line.trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            return Ok(lines);
        }
        lines.push(line.to_owned());
    }
}

fn header<'a>(lines: &'a [String], name: &str) -> Option<&'a str> {
    lines.iter().skip(1).find_map(|line| {
        line.split_once(':')
            .filter(|(key, _)| key.trim().eq_ignore_ascii_case(name))
            .map(|(_, value)| value.trim())
    })
}

fn content(reader: &mut impl Read, lines: &[String], limit: usize) -> io::Result<Value> {
    let length = header(lines, "content-length")
        .map(str::parse::<usize>)
        .transpose()
        .map_err(|_| invalid("bad content length"))?
        .unwrap_or(0);
    if length > limit {
        return Err(invalid("the body is too large"));
    }
    let mut bytes = vec![0; length];
    reader.read_exact(&mut bytes)?;
    match length {
        0 => Ok(Value::Null),
        _ => serde_json::from_slice(&bytes).map_err(|e| invalid(e.to_string())),
    }
}

pub fn parse(stream: &TcpStream) -> io::Result<Request> {
    let mut reader = BufReader::new(stream);
    let lines = lines(&mut reader)?;
    let mut first = lines
        .first()
        .ok_or_else(|| invalid("empty request"))?
        .split(' ');
    let method = first.next().unwrap_or_default().to_owned();
    let path = first.next().unwrap_or_default().to_owned();
    let secret = header(&lines, "authorization")
        .and_then(|value| value.strip_prefix(BEARER))
        .map(str::to_owned);
    let body = content(&mut reader, &lines, ASKED)?;
    Ok(Request {
        method,
        path,
        secret,
        body,
    })
}

pub fn read(stream: &TcpStream) -> io::Result<Request> {
    let request = parse(stream)?;
    match request.method.as_str() {
        "POST" => Ok(request),
        _ => Err(invalid("only POST is served")),
    }
}

pub fn send(stream: &TcpStream, status: u16, kind: &str, bytes: &[u8]) -> io::Result<()> {
    let reason = REASONS
        .iter()
        .find(|(code, _)| *code == status)
        .map_or("Error", |(_, reason)| reason);
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    )?;
    stream.write_all(bytes)?;
    stream.flush()
}

pub fn reply(stream: &TcpStream, status: u16, body: &Value) -> io::Result<()> {
    send(
        stream,
        status,
        "application/json",
        body.to_string().as_bytes(),
    )
}

pub fn post(
    address: &str,
    path: &str,
    secret: Option<&str>,
    body: &Value,
    wait: Duration,
) -> io::Result<(u16, Value)> {
    let target = address
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| invalid(format!("{address} is not an address")))?;
    let mut stream = TcpStream::connect_timeout(&target, CONNECT)?;
    stream.set_read_timeout(Some(wait))?;
    stream.set_write_timeout(Some(CONNECT))?;
    let text = body.to_string();
    let auth = secret
        .map(|s| format!("Authorization: {BEARER}{s}\r\n"))
        .unwrap_or_default();
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )?;
    stream.flush()?;
    let mut reader = BufReader::new(&stream);
    let lines = lines(&mut reader)?;
    let status = lines
        .first()
        .and_then(|line| line.split(' ').nth(1))
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| invalid("the host did not answer over HTTP"))?;
    Ok((status, content(&mut reader, &lines, ANSWERED)?))
}
