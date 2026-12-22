use std::fmt;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub line: Option<usize>,
    pub field: String,
    pub message: String,
}

impl Problem {
    pub fn new(file: &str, line: Option<usize>, field: &str, message: impl Into<String>) -> Self {
        Self {
            file: file.to_owned(),
            line,
            field: field.to_owned(),
            message: message.into(),
        }
    }

    pub fn in_file(file: &str, message: impl Into<String>) -> Self {
        Self::new(file, None, "", message)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.file)?;
        if let Some(line) = self.line {
            write!(f, " line {line}")?;
        }
        if !self.field.is_empty() {
            write!(f, ", {}", self.field)?;
        }
        write!(f, ": {}", self.message)
    }
}

impl std::error::Error for Problem {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_as_file_line_field_and_message() {
        let problem = Problem::new(
            "plugin.json",
            Some(7),
            "settings[1].type",
            "no type named x",
        );
        assert_eq!(
            problem.to_string(),
            "plugin.json line 7, settings[1].type: no type named x"
        );
        assert_eq!(
            Problem::in_file("main.rhai", "missing").to_string(),
            "main.rhai: missing"
        );
    }
}
