use std::{
    fs,
    net::{TcpListener, TcpStream},
    path::{Component, Path, PathBuf},
    sync::Arc,
    thread,
};

use serde_json::{json, Value};

use crate::{
    live::{http, Live},
    Studio,
};

const SHIM: &str = "/harness.js";
const ENTRY: &str = "/index.html";
const TYPES: [(&str, &str); 9] = [
    ("html", "text/html; charset=utf-8"),
    ("js", "text/javascript; charset=utf-8"),
    ("mjs", "text/javascript; charset=utf-8"),
    ("css", "text/css; charset=utf-8"),
    ("json", "application/json"),
    ("svg", "image/svg+xml"),
    ("png", "image/png"),
    ("wasm", "application/wasm"),
    ("woff2", "font/woff2"),
];

pub struct Harness {
    ui: PathBuf,
    shim: String,
    studio: Studio,
}

fn kind(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default();
    TYPES
        .iter()
        .find(|(known, _)| *known == extension)
        .map_or("application/octet-stream", |(_, kind)| kind)
}

fn inside(root: &Path, path: &str) -> Option<PathBuf> {
    let relative = Path::new(path.split('?').next()?.trim_start_matches('/'));
    relative
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| root.join(relative))
}

impl Harness {
    pub fn new(ui: &Path, shim: &Path, config: &Path) -> std::io::Result<Self> {
        let studio = Studio::default();
        studio.settings.attach(&config.join("settings.json"));
        studio.crashes.attach(&studio.settings);
        studio.journal.attach(&studio.settings);
        studio.schedules.attach(&studio.settings);
        studio
            .library
            .attach(&studio.settings.directory().join(crate::library::FOLDER));
        crate::logs::attach(&studio.settings);
        studio.plugins.load(&studio.settings);
        Ok(Self {
            ui: ui.to_owned(),
            shim: fs::read_to_string(shim)?,
            studio,
        })
    }

    pub fn serve(self, listener: TcpListener) {
        let harness = Arc::new(self);
        let bound = harness.clone();
        harness
            .studio
            .live
            .bind(Arc::new(move |run| run(&bound.studio)));
        for stream in listener.incoming().flatten() {
            let harness = harness.clone();
            thread::spawn(move || harness.answer(&stream));
        }
    }

    fn call(&self, body: &Value) -> (u16, Value) {
        let endpoint = body["endpoint"].as_str().unwrap_or_default();
        match Live::route(&self.studio, endpoint, &body["args"]) {
            Ok(value) => (200, json!({ "value": value })),
            Err(fault) => (409, json!({ "error": fault })),
        }
    }

    fn page(&self, path: &str) -> Option<(&'static str, Vec<u8>)> {
        if path == SHIM {
            return Some((kind(Path::new(SHIM)), self.shim.clone().into_bytes()));
        }
        let file = inside(&self.ui, path)?;
        let bytes = fs::read(&file).ok()?;
        match path.starts_with(ENTRY) {
            true => {
                let page = String::from_utf8_lossy(&bytes).replacen(
                    "<script",
                    &format!("<script src=\"{SHIM}\"></script>\n<script"),
                    1,
                );
                Some((kind(&file), page.into_bytes()))
            }
            false => Some((kind(&file), bytes)),
        }
    }

    fn answer(&self, stream: &TcpStream) {
        let Ok(request) = http::parse(stream) else {
            return;
        };
        let _ = match (request.method.as_str(), request.path.as_str()) {
            ("POST", "/call") => {
                let (status, body) = self.call(&request.body);
                http::reply(stream, status, &body)
            }
            ("GET", path) => match self.page(path) {
                Some((kind, bytes)) => http::send(stream, 200, kind, &bytes),
                None => http::send(stream, 404, "text/plain", b"not found"),
            },
            _ => http::send(stream, 404, "text/plain", b"not found"),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_only_inside_the_interface_folder() {
        let root = Path::new("ui");
        assert_eq!(
            inside(root, "/js/main.js?v=2"),
            Some(root.join("js/main.js"))
        );
        assert_eq!(inside(root, "/../Cargo.toml"), None);
        assert_eq!(kind(Path::new("a/b.wasm")), "application/wasm");
        assert_eq!(kind(Path::new("a/b")), "application/octet-stream");
    }
}
