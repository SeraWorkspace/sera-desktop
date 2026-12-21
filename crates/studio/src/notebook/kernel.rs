use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
};

use serde_json::{json, Value};

const SOURCE: &str = include_str!("kernel.py");
const ENVIRONMENT: [(&str, &str); 3] = [
    ("PYTHONIOENCODING", "utf-8"),
    ("PYTHONUNBUFFERED", "1"),
    ("MPLBACKEND", "Agg"),
];

static ISSUED: AtomicU64 = AtomicU64::new(0);

pub struct Kernel {
    pub interpreter: String,
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
    script: PathBuf,
}

fn stopped(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::BrokenPipe, message.to_owned())
}

impl Kernel {
    pub fn start(interpreter: &str, folder: &Path) -> io::Result<Self> {
        let script = std::env::temp_dir().join(format!(
            "sera-kernel-{}-{}.py",
            std::process::id(),
            ISSUED.fetch_add(1, Ordering::SeqCst)
        ));
        fs::write(&script, SOURCE)?;
        let mut child = Command::new(interpreter)
            .arg(&script)
            .current_dir(
                Some(folder)
                    .filter(|f| f.is_dir())
                    .unwrap_or(Path::new(".")),
            )
            .envs(ENVIRONMENT)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("could not start {interpreter}: {error}"),
                )
            })?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| stopped("no kernel input"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| stopped("no kernel output"))?;
        Ok(Self {
            interpreter: interpreter.to_owned(),
            child,
            input,
            output: BufReader::new(output),
            script,
        })
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    pub fn execute(&mut self, code: &str) -> io::Result<Value> {
        let id = ISSUED.fetch_add(1, Ordering::SeqCst);
        writeln!(self.input, "{}", json!({ "id": id, "code": code }))?;
        self.input.flush()?;
        let mut line = String::new();
        match self.output.read_line(&mut line)? {
            0 => Err(stopped("the kernel stopped, restart it to run cells again")),
            _ => serde_json::from_str(&line).map_err(|error| io::Error::other(error.to_string())),
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_file(&self.script);
    }
}
