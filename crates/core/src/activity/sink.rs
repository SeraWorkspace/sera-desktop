use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

use super::{Entry, Level};

pub type Emit = fn(&Entry);

pub struct Sink(pub &'static str, pub &'static str, pub Emit);

impl Sink {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn write(&self, entry: &Entry) {
        (self.2)(entry)
    }
}

inventory::collect!(Sink);

pub fn all() -> impl Iterator<Item = &'static Sink> {
    inventory::iter::<Sink>.into_iter()
}

pub const RECENT: usize = 2000;
pub const CAP: u64 = 5 * 1024 * 1024;
pub const KEEP: usize = 3;
const OFF: u8 = u8::MAX;

type Listener = Arc<dyn Fn(&Entry) + Send + Sync>;

struct Rotating {
    path: PathBuf,
    cap: u64,
}

static MEMORY: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());
static FILE: Mutex<Option<Rotating>> = Mutex::new(None);
static STDERR: AtomicU8 = AtomicU8::new(OFF);
static LISTENERS: Mutex<Vec<Listener>> = Mutex::new(Vec::new());

fn guard<T>(mutex: &'static Mutex<T>) -> MutexGuard<'static, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn recent() -> Vec<Entry> {
    guard(&MEMORY).iter().cloned().collect()
}

pub fn clear() {
    guard(&MEMORY).clear();
}

pub fn write_to(path: &Path, cap: u64) {
    *guard(&FILE) = Some(Rotating {
        path: path.to_owned(),
        cap,
    });
}

pub fn file() -> Option<PathBuf> {
    guard(&FILE).as_ref().map(|rotating| rotating.path.clone())
}

pub fn print_from(level: Option<Level>) {
    STDERR.store(level.map_or(OFF, Level::rank), Ordering::Relaxed);
}

pub fn listen(listener: impl Fn(&Entry) + Send + Sync + 'static) {
    guard(&LISTENERS).push(Arc::new(listener));
}

pub fn rotated(path: &Path, at: usize) -> PathBuf {
    let stem = path
        .file_stem()
        .map_or_else(Default::default, |s| s.to_string_lossy().into_owned());
    let extension = path
        .extension()
        .map_or_else(Default::default, |e| e.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}.{at}.{extension}"))
}

fn rotate(path: &Path) -> io::Result<()> {
    (1..KEEP).rev().try_for_each(|at| {
        let older = rotated(path, at);
        match older.exists() {
            true => fs::rename(&older, rotated(path, at + 1)),
            false => Ok(()),
        }
    })?;
    fs::rename(path, rotated(path, 1))
}

fn append(rotating: &Rotating, entry: &Entry) -> io::Result<()> {
    if fs::metadata(&rotating.path).is_ok_and(|meta| meta.len() >= rotating.cap) {
        rotate(&rotating.path)?;
    }
    rotating.path.parent().map(fs::create_dir_all).transpose()?;
    let mut out = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&rotating.path)?;
    writeln!(out, "{}", entry.json())
}

fn memory(entry: &Entry) {
    let mut memory = guard(&MEMORY);
    memory.push_back(entry.clone());
    while memory.len() > RECENT {
        memory.pop_front();
    }
}

fn lines(entry: &Entry) {
    if let Some(rotating) = guard(&FILE).as_ref() {
        let _ = append(rotating, entry);
    }
}

fn stderr(entry: &Entry) {
    let floor = STDERR.load(Ordering::Relaxed);
    if floor != OFF && entry.level.rank() >= floor {
        eprintln!("{}", entry.json());
    }
}

fn listeners(entry: &Entry) {
    let listening: Vec<Listener> = guard(&LISTENERS).clone();
    listening.iter().for_each(|listener| listener(entry));
}

inventory::submit! { Sink("memory", "Recent entries kept for the Logs view", memory) }
inventory::submit! { Sink("file", "JSON Lines files in the config folder, rotated by size", lines) }
inventory::submit! { Sink("stderr", "JSON Lines on the error output, from the command line", stderr) }
inventory::submit! { Sink("listeners", "Windows and plugins following the log live", listeners) }
