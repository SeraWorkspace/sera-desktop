use std::{
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        mpsc::{self, Receiver, RecvTimeoutError},
        Mutex,
    },
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{lock, probe, Origin, Source};

pub const SCRIPT: &str = include_str!("render.py");
const FILE: &str = "render.py";
const PATH: &str = "PYTHONPATH";
const START: Duration = Duration::from_secs(60);
const LIMIT: Duration = Duration::from_secs(120);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    #[serde(default)]
    pub args: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Request {
    pub family: String,
    #[serde(default)]
    pub kwargs: Value,
    #[serde(default)]
    pub methods: Vec<Call>,
}

#[derive(Debug, Default, Deserialize)]
struct Reply {
    #[serde(default)]
    ready: Option<String>,
    #[serde(default)]
    html: Option<String>,
    #[serde(default)]
    error: Option<String>,
}

struct Warm {
    key: String,
    child: Child,
    input: ChildStdin,
    replies: Receiver<String>,
}

impl Drop for Warm {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn key(source: &Source) -> String {
    [&source.interpreter, &source.package, &source.fingerprint]
        .map(String::as_str)
        .join("\u{0}")
}

fn site(source: &Source) -> Option<PathBuf> {
    Path::new(&source.package).parent().map(Path::to_owned)
}

impl Warm {
    fn start(source: &Source, folder: &Path) -> io::Result<Warm> {
        let script = probe::written(folder, FILE, SCRIPT)?;
        let mut command = Command::new(&source.interpreter);
        command
            .arg("-u")
            .arg(&script)
            .current_dir(folder)
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if let Some(site) = site(source) {
            let existing = std::env::var_os(PATH).unwrap_or_default();
            let joined =
                std::env::join_paths(std::iter::once(site).chain(std::env::split_paths(&existing)))
                    .map_err(io::Error::other)?;
            command.env(PATH, joined);
        }
        let mut child = probe::quiet(&mut command).spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("no stdin"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no stdout"))?;
        let (sender, replies) = mpsc::channel();
        thread::spawn(move || {
            BufReader::new(output)
                .lines()
                .map_while(Result::ok)
                .try_for_each(|line| sender.send(line))
        });
        let mut warm = Warm {
            key: key(source),
            child,
            input,
            replies,
        };
        match warm.receive(START)?.ready {
            Some(_) => Ok(warm),
            None => Err(io::Error::other("SeraPlot did not start")),
        }
    }

    fn receive(&mut self, limit: Duration) -> io::Result<Reply> {
        match self.replies.recv_timeout(limit) {
            Ok(line) => serde_json::from_str(&line).map_err(io::Error::other),
            Err(RecvTimeoutError::Timeout) => Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "SeraPlot took too long to draw this chart",
            )),
            Err(RecvTimeoutError::Disconnected) => {
                Err(io::Error::other("the SeraPlot worker stopped"))
            }
        }
    }

    fn draw(&mut self, request: &Request) -> io::Result<Reply> {
        let mut line = serde_json::to_string(request)?;
        line.push('\n');
        self.input.write_all(line.as_bytes())?;
        self.input.flush()?;
        self.receive(LIMIT)
    }
}

#[derive(Default)]
pub struct Worker(Mutex<Option<Warm>>);

impl Worker {
    pub fn warm(&self, source: &Source, folder: &Path) -> io::Result<()> {
        let mut slot = lock(&self.0);
        let fresh = slot.as_ref().is_some_and(|warm| warm.key == key(source));
        if !fresh {
            *slot = None;
            *slot = Some(Warm::start(source, folder)?);
        }
        Ok(())
    }

    pub fn draw(&self, source: &Source, folder: &Path, request: &Request) -> io::Result<String> {
        if source.origin == Origin::Engine {
            return Err(io::Error::other(
                "no SeraPlot library is installed to draw this chart",
            ));
        }
        self.warm(source, folder)?;
        let mut slot = lock(&self.0);
        let reply = slot
            .as_mut()
            .ok_or_else(|| io::Error::other("the SeraPlot worker stopped"))?
            .draw(request);
        let reply = reply.inspect_err(|_| *slot = None)?;
        match (reply.html, reply.error) {
            (Some(html), _) => Ok(html),
            (None, Some(error)) => Err(io::Error::other(error)),
            (None, None) => Err(io::Error::other("SeraPlot drew nothing")),
        }
    }

    pub fn stop(&self) {
        *lock(&self.0) = None;
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;

    #[test]
    fn draws_through_a_warm_python_and_keeps_it() {
        let Some(python) = probe::tests::python() else {
            return;
        };
        let root = std::env::temp_dir().join(format!("sera-worker-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let package = root.join("site").join(super::super::install::PACKAGE);
        fs::create_dir_all(&package).unwrap();
        fs::write(
            package.join("__init__.py"),
            "__version__ = '9.9.9'\nclass Chart:\n    def __init__(self, html):\n        self.html = html\n    def shout(self, times=1):\n        return Chart(self.html.upper() * times)\ndef bar(labels=(), title=''):\n    return Chart(title + ':' + ','.join(labels))\n",
        )
        .unwrap();
        let source = Source {
            origin: Origin::Release,
            interpreter: python.display().to_string(),
            package: package.display().to_string(),
            fingerprint: "fake".into(),
            ..Source::engine("9.9.9")
        };
        let worker = Worker::default();
        let request = |methods: Vec<Call>| Request {
            family: "bar".into(),
            kwargs: json!({ "labels": ["a", "b"], "title": "t" }),
            methods,
        };
        let folder = root.join("work");
        assert_eq!(
            worker.draw(&source, &folder, &request(vec![])).unwrap(),
            "t:a,b"
        );
        let pid = lock(&worker.0).as_ref().unwrap().child.id();
        let shouted = request(vec![Call {
            name: "shout".into(),
            args: json!({ "times": 2 }),
        }]);
        assert_eq!(
            worker.draw(&source, &folder, &shouted).unwrap(),
            "T:A,BT:A,B"
        );
        assert_eq!(lock(&worker.0).as_ref().unwrap().child.id(), pid);
        let missing = Request {
            family: "nothing".into(),
            ..request(vec![])
        };
        assert!(worker
            .draw(&source, &folder, &missing)
            .unwrap_err()
            .to_string()
            .contains("AttributeError"));
        assert_eq!(lock(&worker.0).as_ref().unwrap().child.id(), pid);
        assert!(worker
            .draw(&Source::engine("9.9.9"), &folder, &request(vec![]))
            .is_err());
        worker.stop();
        fs::remove_dir_all(root).unwrap();
    }
}
