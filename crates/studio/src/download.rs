use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::Duration,
};

use sera_desktop_core::{source, Fingerprint};
use ureq::{
    tls::{RootCerts, TlsConfig, TlsProvider},
    Agent,
};

use crate::Fault;

pub const FOLDER: &str = "downloads";
const SCHEMES: [&str; 2] = ["https://", "http://"];
const CHUNK: usize = 64 * 1024;
const FALLBACK: &str = "txt";
const MIMES: [(&str, &str); 7] = [
    ("text/csv", "csv"),
    ("text/tab-separated-values", "tsv"),
    ("application/json", "json"),
    ("application/x-ndjson", "ndjson"),
    (
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "xlsx",
    ),
    ("application/vnd.oasis.opendocument.spreadsheet", "ods"),
    ("application/vnd.sqlite3", "sqlite"),
];

#[derive(Default)]
pub struct Transfer {
    received: AtomicU64,
    total: AtomicU64,
    cancelled: AtomicBool,
}

impl Transfer {
    pub fn progress(&self) -> (u64, Option<u64>) {
        let total = self.total.load(Ordering::Relaxed);
        (
            self.received.load(Ordering::Relaxed),
            (total > 0).then_some(total),
        )
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }
}

#[derive(Default)]
pub struct Downloads(Mutex<HashMap<String, Arc<Transfer>>>);

impl Downloads {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Arc<Transfer>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, id: &str) -> Option<Arc<Transfer>> {
        self.lock().get(id).cloned()
    }

    pub fn fetch(&self, id: &str, url: &str, dir: &Path) -> Result<PathBuf, Fault> {
        let transfer = Arc::new(Transfer::default());
        self.lock().insert(id.to_owned(), transfer.clone());
        let outcome = fetch(&transfer, url.trim(), dir);
        self.lock().remove(id);
        outcome
    }
}

fn fault(error: impl ToString) -> Fault {
    Fault::new(error.to_string())
}

fn agent() -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_connect(Some(Duration::from_secs(15)))
        .user_agent(concat!("sera-desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .into()
}

pub fn text(url: &str) -> Result<String, String> {
    if !SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        return Err("only http and https addresses can be read".into());
    }
    agent()
        .get(url)
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(|error| error.to_string())
}

pub fn bytes(url: &str, limit: u64) -> Result<Vec<u8>, String> {
    if !SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        return Err("only http and https addresses can be downloaded".into());
    }
    agent()
        .get(url)
        .call()
        .and_then(|mut response| response.body_mut().with_config().limit(limit).read_to_vec())
        .map_err(|error| format!("{url}: {error}"))
}

fn extension(mime: Option<&str>) -> &'static str {
    let mime = mime.and_then(|m| m.split(';').next()).map(str::trim);
    MIMES
        .iter()
        .find(|(known, _)| Some(*known) == mime)
        .map_or(FALLBACK, |(_, extension)| extension)
}

pub fn name(url: &str, mime: Option<&str>) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    let last = path
        .split_once('/')
        .map_or("", |(_, path)| path)
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let clean: String = last
        .chars()
        .map(
            |c| match c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                true => c,
                false => '_',
            },
        )
        .collect();
    let stem = match clean.trim_matches(['.', '_']) {
        "" => "download",
        stem => stem,
    };
    let known = Path::new(stem)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| source::for_extension(e).is_some());
    match known {
        true => stem.to_owned(),
        false => format!("{stem}.{}", extension(mime)),
    }
}

const PATIENCE: Duration = Duration::from_secs(30);

pub fn post(url: &str, body: &str) -> Result<(), String> {
    agent()
        .post(url)
        .config()
        .timeout_global(Some(PATIENCE))
        .build()
        .header("content-type", "application/json")
        .send(body)
        .map(drop)
        .map_err(|error| error.to_string())
}

pub fn request(url: &str) -> Result<ureq::http::Response<ureq::Body>, Fault> {
    agent().get(url).call().map_err(|error| match error {
        ureq::Error::StatusCode(code) => {
            Fault::new(format!("the server answered {code} for this address"))
        }
        other => fault(other),
    })
}

pub fn save(transfer: &Transfer, body: &mut ureq::Body, path: &Path) -> Result<(), Fault> {
    transfer
        .total
        .store(body.content_length().unwrap_or(0), Ordering::Relaxed);
    let partial = path.with_file_name(format!(
        "{}.part",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    let mut file = File::create(&partial).map_err(fault)?;
    let mut reader = body.as_reader();
    let mut buffer = vec![0; CHUNK];
    let copied = loop {
        if transfer.cancelled() {
            break Err(Fault::new("the download was cancelled"));
        }
        match reader.read(&mut buffer) {
            Ok(0) => break file.flush().map_err(fault),
            Ok(read) => {
                if let Err(error) = file.write_all(&buffer[..read]) {
                    break Err(fault(error));
                }
                transfer.received.fetch_add(read as u64, Ordering::Relaxed);
            }
            Err(error) => break Err(fault(error)),
        }
    };
    drop(file);
    match copied {
        Ok(()) => fs::rename(&partial, path).map_err(fault),
        Err(error) => {
            let _ = fs::remove_file(&partial);
            Err(error)
        }
    }
}

fn fetch(transfer: &Transfer, url: &str, dir: &Path) -> Result<PathBuf, Fault> {
    if !SCHEMES.iter().any(|scheme| url.starts_with(scheme)) {
        return Err(Fault::new("only http and https addresses can be opened"));
    }
    let mut response = request(url)?;
    let body = response.body_mut();
    let folder = dir
        .join(FOLDER)
        .join(&Fingerprint::bytes(url.as_bytes()).to_string()[..8]);
    fs::create_dir_all(&folder).map_err(fault)?;
    let path = folder.join(name(url, body.mime_type()));
    match save(transfer, body, &path) {
        Ok(()) => Ok(path),
        Err(error) => {
            let _ = fs::remove_dir(&folder);
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{net::TcpListener, thread};

    use super::*;

    fn serve(body: Vec<u8>, mime: &'static str, pause: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        thread::spawn(move || {
            for stream in listener.incoming().take(1) {
                let mut stream = stream.unwrap();
                let mut request = [0; 1024];
                let _ = stream.read(&mut request);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                for part in body.chunks(CHUNK / 4) {
                    if stream.write_all(part).is_err() {
                        break;
                    }
                    thread::sleep(pause);
                }
            }
        });
        format!("http://{address}")
    }

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sera-download-{tag}-{}", std::process::id()))
    }

    #[test]
    fn names_files_from_the_address_or_the_content_type() {
        assert_eq!(name("https://x.org/data/sales.csv?v=2", None), "sales.csv");
        assert_eq!(
            name("https://x.org/api/rows", Some("text/csv; charset=utf-8")),
            "rows.csv"
        );
        assert_eq!(
            name("https://x.org/", Some("application/json")),
            "download.json"
        );
        assert_eq!(
            name("https://x.org/a b/r%C3%A9sum.xlsx", None),
            "r_C3_A9sum.xlsx"
        );
        assert_eq!(
            name("https://x.org/feed", Some("application/octet-stream")),
            "feed.txt"
        );
    }

    #[test]
    fn downloads_a_file_and_reports_its_size() {
        let body = b"city,sales\nParis,3\nLyon,5\n".to_vec();
        let url = format!("{}/cities", serve(body.clone(), "text/csv", Duration::ZERO));
        let downloads = Downloads::default();
        let path = downloads.fetch("a", &url, &scratch("ok")).unwrap();
        assert_eq!(path.file_name().unwrap(), "cities.csv");
        assert_eq!(fs::read(&path).unwrap(), body);
        assert!(downloads.get("a").is_none());
        let _ = fs::remove_dir_all(scratch("ok"));
    }

    #[test]
    fn cancels_a_running_download_and_leaves_nothing_behind() {
        let url = format!(
            "{}/big.csv",
            serve(vec![b'1'; CHUNK * 8], "text/csv", Duration::from_millis(40))
        );
        let downloads = Arc::new(Downloads::default());
        let dir = scratch("cancel");
        let worker = {
            let (downloads, dir) = (downloads.clone(), dir.clone());
            thread::spawn(move || downloads.fetch("b", &url, &dir))
        };
        let transfer = loop {
            match downloads.get("b") {
                Some(transfer) if transfer.progress().0 > 0 => break transfer,
                _ => thread::sleep(Duration::from_millis(5)),
            }
        };
        assert_eq!(transfer.progress().1, Some((CHUNK * 8) as u64));
        transfer.cancel();
        let error = worker.join().unwrap().unwrap_err();
        assert_eq!(error.to_string(), "the download was cancelled");
        assert_eq!(fs::read_dir(dir.join(FOLDER)).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_other_schemes() {
        let error = Downloads::default()
            .fetch("c", "file:///etc/passwd", &scratch("scheme"))
            .unwrap_err();
        assert_eq!(
            error.to_string(),
            "only http and https addresses can be opened"
        );
    }
}
