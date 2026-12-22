use std::{
    fs::{self, File, OpenOptions},
    io::{self, BufRead, BufReader, ErrorKind, Read, Write},
    net::{TcpStream, UdpSocket},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};

use crate::Fault;

pub const FOLDER: &str = "streams";
const WAIT: Duration = Duration::from_millis(200);
const PACE: Duration = Duration::from_millis(40);
const DATAGRAM: usize = 64 * 1024;
const FIRST: Duration = Duration::from_secs(5);

type Open = fn(&str) -> io::Result<Box<dyn Read + Send>>;

pub struct Feed(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub Open,
    pub Ending,
);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    Follows,
    Ends,
    Paced,
}

inventory::collect!(Feed);

impl Feed {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn hint(&self) -> &'static str {
        self.2
    }

    pub fn ending(&self) -> Ending {
        self.4
    }

    pub fn find(id: &str) -> Option<&'static Feed> {
        all().into_iter().find(|feed| feed.id() == id)
    }
}

pub fn all() -> Vec<&'static Feed> {
    inventory::iter::<Feed>.into_iter().collect()
}

fn file(target: &str) -> io::Result<Box<dyn Read + Send>> {
    Ok(Box::new(File::open(target)?))
}

fn tcp(target: &str) -> io::Result<Box<dyn Read + Send>> {
    let stream = TcpStream::connect(target)?;
    stream.set_read_timeout(Some(WAIT))?;
    Ok(Box::new(stream))
}

struct Datagrams(UdpSocket, Vec<u8>, usize);

impl Read for Datagrams {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.2 >= self.1.len() {
            let mut buffer = vec![0; DATAGRAM];
            let size = self.0.recv(&mut buffer)?;
            buffer.truncate(size);
            if !buffer.ends_with(b"\n") {
                buffer.push(b'\n');
            }
            self.1 = buffer;
            self.2 = 0;
        }
        let size = out.len().min(self.1.len() - self.2);
        out[..size].copy_from_slice(&self.1[self.2..self.2 + size]);
        self.2 += size;
        Ok(size)
    }
}

fn udp(target: &str) -> io::Result<Box<dyn Read + Send>> {
    let socket = UdpSocket::bind(target)?;
    socket.set_read_timeout(Some(WAIT))?;
    Ok(Box::new(Datagrams(socket, Vec::new(), 0)))
}

fn serial(target: &str) -> io::Result<Box<dyn Read + Send>> {
    let device = match cfg!(windows) && !target.starts_with(r"\\") {
        true => format!(r"\\.\{target}"),
        false => target.to_owned(),
    };
    Ok(Box::new(File::open(device)?))
}

inventory::submit! { Feed("file", "Growing file", "C:/logs/sensor.csv", file, Ending::Follows) }
inventory::submit! { Feed("tcp", "TCP socket", "127.0.0.1:9000", tcp, Ending::Ends) }
inventory::submit! { Feed("udp", "UDP port", "0.0.0.0:9000", udp, Ending::Follows) }
inventory::submit! { Feed("serial", "Serial port", "COM3 or /dev/ttyUSB0", serial, Ending::Follows) }
inventory::submit! { Feed("replay", "Recording", "C:/recordings/sensor.csv", file, Ending::Paced) }

#[derive(Default)]
pub struct Flow {
    lines: AtomicUsize,
    stopped: AtomicBool,
    running: AtomicBool,
    error: Mutex<Option<String>>,
}

impl Flow {
    pub fn lines(&self) -> usize {
        self.lines.load(Ordering::Relaxed)
    }

    pub fn running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub fn error(&self) -> Option<String> {
        self.error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    fn fail(&self, error: io::Error) {
        *self
            .error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(error.to_string());
    }

    fn pump(&self, reader: Box<dyn Read + Send>, ending: Ending, capture: &mut File) {
        let mut reader = BufReader::new(reader);
        let mut line = String::new();
        while !self.stopped() {
            match reader.read_line(&mut line) {
                Ok(0) if ending == Ending::Follows => thread::sleep(WAIT),
                Ok(0) => break,
                Ok(_) if !line.ends_with('\n') => {}
                Ok(_) => {
                    if !line.trim().is_empty() {
                        if let Err(error) = capture.write_all(line.as_bytes()) {
                            return self.fail(error);
                        }
                        self.lines.fetch_add(1, Ordering::Relaxed);
                    }
                    line.clear();
                    if ending == Ending::Paced {
                        thread::sleep(PACE);
                    }
                }
                Err(error)
                    if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return self.fail(error),
            }
        }
    }
}

pub struct Stream {
    pub id: usize,
    pub feed: &'static Feed,
    pub target: String,
    pub path: PathBuf,
    pub flow: Arc<Flow>,
}

#[derive(Default)]
pub struct Streams(Mutex<Vec<Arc<Stream>>>, AtomicUsize);

fn extension(first: &str) -> &'static str {
    match first.trim_start().starts_with('{') {
        true => "jsonl",
        false => "csv",
    }
}

fn stem(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    match kept.is_empty() {
        true => "stream".to_owned(),
        false => kept,
    }
}

impl Streams {
    fn lock(&self) -> MutexGuard<'_, Vec<Arc<Stream>>> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn get(&self, id: usize) -> Option<Arc<Stream>> {
        self.lock().iter().find(|s| s.id == id).cloned()
    }

    pub fn list(&self) -> Vec<Arc<Stream>> {
        self.lock().clone()
    }

    pub fn start(
        &self,
        feed: &'static Feed,
        target: &str,
        name: &str,
        folder: &Path,
    ) -> Result<Arc<Stream>, Fault> {
        let reader = (feed.3)(target).map_err(|e| Fault::new(format!("{target}: {e}")))?;
        let mut reader = BufReader::new(reader);
        let mut first = String::new();
        let started = Instant::now();
        while first.trim().is_empty() {
            if started.elapsed() > FIRST {
                return Err(Fault::new(format!("{target} sent nothing yet")));
            }
            match reader.read_line(&mut first) {
                Ok(0) if feed.ending() == Ending::Follows => thread::sleep(WAIT),
                Ok(0) => return Err(Fault::new(format!("{target} sent nothing yet"))),
                Ok(_) => {}
                Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
                Err(e) => return Err(Fault::new(format!("{target}: {e}"))),
            }
        }
        fs::create_dir_all(folder).map_err(|e| Fault::new(e.to_string()))?;
        let id = self.1.fetch_add(1, Ordering::Relaxed) + 1;
        let path = folder.join(format!("{}-{id}.{}", stem(name), extension(&first)));
        let mut capture = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
            .map_err(|e| Fault::new(e.to_string()))?;
        capture
            .write_all(first.as_bytes())
            .map_err(|e| Fault::new(e.to_string()))?;
        let flow = Arc::new(Flow::default());
        flow.lines.store(1, Ordering::Relaxed);
        flow.running.store(true, Ordering::Relaxed);
        let stream = Arc::new(Stream {
            id,
            feed,
            target: target.to_owned(),
            path,
            flow: Arc::clone(&flow),
        });
        self.lock().push(Arc::clone(&stream));
        let ending = feed.ending();
        thread::spawn(move || {
            flow.pump(Box::new(reader), ending, &mut capture);
            flow.running.store(false, Ordering::Relaxed);
        });
        Ok(stream)
    }

    pub fn stop(&self, id: usize) -> bool {
        self.get(id).map(|stream| stream.flow.stop()).is_some()
    }

    pub fn forget(&self, id: usize) -> bool {
        self.stop(id);
        let mut streams = self.lock();
        let before = streams.len();
        streams.retain(|s| s.id != id);
        streams.len() < before
    }
}

#[cfg(test)]
mod tests {
    use std::{io::Write, net::TcpListener};

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sera-streams-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn until(check: impl Fn() -> bool) {
        let started = Instant::now();
        while !check() {
            assert!(started.elapsed() < Duration::from_secs(10), "timed out");
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn every_feed_is_listed_once() {
        let ids: Vec<_> = all().iter().map(|f| f.id()).collect();
        assert!(ids
            .iter()
            .all(|id| ids.iter().filter(|o| *o == id).count() == 1));
        assert!(["file", "tcp", "udp", "serial", "replay"]
            .iter()
            .all(|id| Feed::find(id).is_some()));
    }

    #[test]
    fn follows_a_growing_file_and_captures_its_lines() {
        let dir = folder("file");
        let source = dir.join("sensor.csv");
        fs::write(&source, "t,value\n1,10\n").unwrap();
        let streams = Streams::default();
        let feed = Feed::find("file").unwrap();
        let stream = streams
            .start(feed, source.to_str().unwrap(), "sensor", &dir.join("out"))
            .unwrap();
        until(|| stream.flow.lines() == 2);
        let mut more = OpenOptions::new().append(true).open(&source).unwrap();
        more.write_all(b"2,12\n3,").unwrap();
        until(|| stream.flow.lines() == 3);
        more.write_all(b"15\n").unwrap();
        until(|| stream.flow.lines() == 4);
        assert!(streams.stop(stream.id));
        until(|| !stream.flow.running());
        assert_eq!(
            fs::read_to_string(&stream.path).unwrap(),
            "t,value\n1,10\n2,12\n3,15\n"
        );
        assert!(stream.path.extension().is_some_and(|e| e == "csv"));
    }

    #[test]
    fn reads_json_lines_from_a_socket_until_it_closes() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();
        let server = thread::spawn(move || {
            let (mut client, _) = listener.accept().unwrap();
            client
                .write_all(b"{\"t\":1,\"v\":2}\n{\"t\":2,\"v\":3}\n")
                .unwrap();
        });
        let dir = folder("tcp");
        let streams = Streams::default();
        let stream = streams
            .start(Feed::find("tcp").unwrap(), &address, "socket", &dir)
            .unwrap();
        server.join().unwrap();
        until(|| !stream.flow.running());
        assert_eq!(stream.flow.lines(), 2);
        assert!(stream.path.extension().is_some_and(|e| e == "jsonl"));
        assert!(streams.forget(stream.id));
        assert!(streams.get(stream.id).is_none());
    }

    #[test]
    fn replays_a_recording_to_its_end() {
        let dir = folder("replay");
        let recording = dir.join("recorded.csv");
        fs::write(&recording, "t,value\n1,1\n2,2\n3,3\n").unwrap();
        let streams = Streams::default();
        let stream = streams
            .start(
                Feed::find("replay").unwrap(),
                recording.to_str().unwrap(),
                "again",
                &dir.join("out"),
            )
            .unwrap();
        until(|| !stream.flow.running());
        assert_eq!(stream.flow.lines(), 4);
        assert_eq!(
            fs::read_to_string(&stream.path).unwrap(),
            fs::read_to_string(&recording).unwrap()
        );
    }

    #[test]
    fn an_unreachable_target_fails_to_start() {
        let streams = Streams::default();
        assert!(streams
            .start(
                Feed::find("file").unwrap(),
                "no/such/file.csv",
                "x",
                &folder("missing")
            )
            .is_err());
        assert!(streams.list().is_empty());
    }
}
