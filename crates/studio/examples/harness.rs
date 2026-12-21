use std::{net::TcpListener, path::PathBuf};

use sera_studio::harness::Harness;

const DEFAULTS: [(&str, &str); 4] = [
    ("--port", "4173"),
    ("--ui", "ui"),
    ("--shim", "e2e/harness.js"),
    ("--config", "target/e2e-config"),
];

fn option(args: &[String], name: &str) -> String {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|at| args.get(at + 1).cloned())
        .or_else(|| {
            DEFAULTS
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        })
        .unwrap_or_default()
}

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let path = |name: &str| PathBuf::from(option(&args, name));
    std::fs::create_dir_all(path("--config"))?;
    let harness = Harness::new(&path("--ui"), &path("--shim"), &path("--config"))?;
    let listener =
        TcpListener::bind(("127.0.0.1", option(&args, "--port").parse().unwrap_or(4173)))?;
    println!("harness listening on http://{}", listener.local_addr()?);
    harness.serve(listener);
    Ok(())
}
