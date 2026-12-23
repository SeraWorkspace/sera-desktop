#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lines(Vec<(String, usize)>);

struct Scan<'a> {
    bytes: &'a [u8],
    at: usize,
    line: usize,
    found: Vec<(String, usize)>,
}

impl Scan<'_> {
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }

    fn step(&mut self) {
        if self.peek() == Some(b'\n') {
            self.line += 1;
        }
        self.at += 1;
    }

    fn blank(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
            self.step();
        }
    }

    fn text(&mut self) -> String {
        self.step();
        let start = self.at;
        while let Some(b) = self.peek() {
            match b {
                b'"' => break,
                b'\\' => {
                    self.step();
                    self.step();
                }
                _ => self.step(),
            }
        }
        let text = String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned();
        self.step();
        text
    }

    fn value(&mut self, path: &str) {
        self.blank();
        match self.peek() {
            Some(b'{') => self.object(path),
            Some(b'[') => self.array(path),
            Some(b'"') => drop(self.text()),
            _ => {
                while self
                    .peek()
                    .is_some_and(|b| !b.is_ascii_whitespace() && !b",]}".contains(&b))
                {
                    self.step();
                }
            }
        }
    }

    fn object(&mut self, path: &str) {
        self.step();
        loop {
            self.blank();
            match self.peek() {
                None => return,
                Some(b'}') => return self.step(),
                Some(b'"') => {
                    let line = self.line;
                    let key = format!("{path}/{}", self.text());
                    self.blank();
                    self.peek().is_some_and(|b| b == b':').then(|| self.step());
                    self.found.push((key.clone(), line));
                    self.value(&key);
                }
                Some(_) => self.step(),
            }
        }
    }

    fn array(&mut self, path: &str) {
        self.step();
        let mut index = 0;
        loop {
            self.blank();
            match self.peek() {
                None => return,
                Some(b']') => return self.step(),
                Some(b',') => {
                    index += 1;
                    self.step();
                }
                Some(_) => {
                    let key = format!("{path}/{index}");
                    self.found.push((key.clone(), self.line));
                    self.value(&key);
                }
            }
        }
    }
}

impl Lines {
    pub fn scan(json: &str) -> Self {
        let mut scan = Scan {
            bytes: json.as_bytes(),
            at: 0,
            line: 1,
            found: Vec::new(),
        };
        scan.value("");
        Self(scan.found)
    }

    pub fn line(&self, pointer: &str) -> Option<usize> {
        let mut wanted = pointer;
        loop {
            if let Some((_, line)) = self.0.iter().find(|(path, _)| path == wanted) {
                return Some(*line);
            }
            wanted = &wanted[..wanted.rfind('/')?];
        }
    }
}

pub fn shown(pointer: &str) -> String {
    pointer
        .split('/')
        .filter(|part| !part.is_empty())
        .fold(String::new(), |out, part| {
            match (part.parse::<usize>().is_ok(), out.is_empty()) {
                (true, _) => format!("{out}[{part}]"),
                (false, true) => part.to_owned(),
                (false, false) => format!("{out}.{part}"),
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = "{\n  \"name\": \"Pipes\",\n  \"settings\": [\n    { \"key\": \"a\" },\n    {\n      \"key\": \"b\",\n      \"type\": \"slider\"\n    }\n  ]\n}";

    #[test]
    fn finds_the_line_of_every_field() {
        let lines = Lines::scan(JSON);
        assert_eq!(lines.line("/name"), Some(2));
        assert_eq!(lines.line("/settings/0/key"), Some(4));
        assert_eq!(lines.line("/settings/1/type"), Some(7));
        assert_eq!(lines.line("/settings/1/missing"), Some(5));
        assert_eq!(lines.line("/absent"), None);
    }

    #[test]
    fn shows_pointers_as_paths() {
        assert_eq!(shown("/settings/1/type"), "settings[1].type");
        assert_eq!(shown("/name"), "name");
        assert_eq!(shown(""), "");
    }
}
