use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    thread,
    time::Duration,
};

use serde_json::{json, Value};

const SOURCE: &str = include_str!("kernel.py");
const ENVIRONMENT: [(&str, &str); 3] = [
    ("PYTHONIOENCODING", "utf-8"),
    ("PYTHONUNBUFFERED", "1"),
    ("MPLBACKEND", "Agg"),
];

const GRACE: Duration = Duration::from_secs(3);
const ENDED: &str = "the kernel stopped, restart it to run cells again";
const KILLED: &str =
    "the cell did not stop, so the kernel was restarted and its variables are cleared";

static ISSUED: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct State {
    runs: AtomicU64,
    busy: AtomicBool,
    killed: AtomicBool,
}

#[derive(Clone)]
pub struct Signal {
    pub interpreter: String,
    flag: PathBuf,
    child: Arc<Mutex<Child>>,
    state: Arc<State>,
}

impl Signal {
    pub fn alive(&self) -> bool {
        matches!(super::lock(&self.child).try_wait(), Ok(None))
    }

    pub fn busy(&self) -> bool {
        self.state.busy.load(Ordering::SeqCst)
    }

    pub fn interrupt(&self) -> io::Result<bool> {
        if !self.busy() {
            return Ok(false);
        }
        fs::write(&self.flag, b"")?;
        let run = self.state.runs.load(Ordering::SeqCst);
        let signal = self.clone();
        thread::spawn(move || {
            thread::sleep(GRACE);
            if signal.busy() && signal.state.runs.load(Ordering::SeqCst) == run {
                signal.state.killed.store(true, Ordering::SeqCst);
                let _ = super::lock(&signal.child).kill();
            }
        });
        Ok(true)
    }
}

pub struct Kernel {
    signal: Signal,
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
        let flag = script.with_extension("stop");
        let mut child = Command::new(interpreter)
            .arg(&script)
            .arg(&flag)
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
            signal: Signal {
                interpreter: interpreter.to_owned(),
                flag,
                child: Arc::new(Mutex::new(child)),
                state: Arc::default(),
            },
            input,
            output: BufReader::new(output),
            script,
        })
    }

    pub fn signal(&self) -> Signal {
        self.signal.clone()
    }

    pub fn execute(&mut self, code: &str) -> io::Result<Value> {
        let state = self.signal.state.clone();
        state.runs.fetch_add(1, Ordering::SeqCst);
        state.busy.store(true, Ordering::SeqCst);
        let reply = self.exchange(json!({ "code": code }));
        state.busy.store(false, Ordering::SeqCst);
        reply
    }

    pub fn inspect(&mut self) -> io::Result<Value> {
        self.exchange(json!({ "inspect": true }))
            .map(|reply| reply["variables"].clone())
    }

    pub fn save(&mut self, name: &str, target: &Path) -> io::Result<PathBuf> {
        self.request(json!({ "save": name, "to": target }))
            .map(|_| target.to_owned())
    }

    pub fn snapshot(&mut self, target: &Path) -> io::Result<Value> {
        self.request(json!({ "snapshot": target }))
    }

    pub fn restore(&mut self, source: &Path) -> io::Result<Value> {
        self.request(json!({ "restore": source }))
    }

    pub fn load(
        &mut self,
        name: &str,
        source: &Path,
        library: &str,
        format: &str,
    ) -> io::Result<Value> {
        self.request(json!({ "load": name, "from": source, "library": library, "format": format }))
    }

    pub fn warm(&mut self, library: &str) -> io::Result<Value> {
        self.request(json!({ "warm": true, "library": library }))
    }

    pub fn dump(
        &mut self,
        names: Option<&[String]>,
        folder: &Path,
        stamp: u64,
    ) -> io::Result<Value> {
        let wanted = names.map_or(json!(true), |names| json!(names));
        self.request(json!({ "dump": wanted, "to": folder, "stamp": stamp }))
    }

    pub fn memory(&mut self) -> io::Result<Value> {
        self.request(json!({ "memory": true }))
    }

    fn request(&mut self, request: Value) -> io::Result<Value> {
        let reply = self.exchange(request)?;
        match reply["error"].as_str() {
            Some(error) => Err(io::Error::other(error.to_owned())),
            None => Ok(reply),
        }
    }

    fn exchange(&mut self, mut request: Value) -> io::Result<Value> {
        request["id"] = json!(ISSUED.fetch_add(1, Ordering::SeqCst));
        writeln!(self.input, "{request}")?;
        self.input.flush()?;
        let mut line = String::new();
        match self.output.read_line(&mut line)? {
            0 if self.signal.state.killed.load(Ordering::SeqCst) => Err(stopped(KILLED)),
            0 => Err(stopped(ENDED)),
            _ => serde_json::from_str(&line).map_err(|error| io::Error::other(error.to_string())),
        }
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        let mut child = super::lock(&self.signal.child);
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&self.script);
        let _ = fs::remove_file(&self.signal.flag);
    }
}
