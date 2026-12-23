use std::{fs, io, path::Path};

use serde_json::{json, Value};

use super::{check::TESTS, language, Language, Runtime, MANIFEST};

pub struct Template(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
);

impl Template {
    pub fn kind(&self) -> &'static str {
        self.0
    }

    pub fn summary(&self) -> &'static str {
        self.1
    }

    pub fn key(&self) -> &'static str {
        self.2
    }

    pub fn language(&self) -> &'static Language {
        language::find(self.6).expect("a registered language")
    }

    fn filled(text: &str, id: &str, name: &str) -> String {
        text.replace("{id}", id)
            .replace("{name}", name)
            .replace("{extension}", &id.replace('-', ""))
    }

    pub fn manifest(&self, id: &str, name: &str) -> Value {
        let entry: Value =
            serde_json::from_str(&Self::filled(self.3, id, name)).unwrap_or(Value::Null);
        let mut manifest = json!({
            "id": id,
            "name": name,
            "version": "0.1.0",
            "api": format!("^{}", super::API.major),
            "description": "",
            "author": "",
            "license": "MIT",
        });
        manifest[self.key()] = json!([entry]);
        if let Some(capability) = self.language().capability() {
            manifest["capabilities"] = json!([capability]);
            manifest["environment"] = json!({ "frame": "pandas", "packages": ["pandas>=2"] });
        }
        manifest
    }

    pub fn code(&self, id: &str, name: &str) -> String {
        Self::filled(self.4, id, name)
    }

    pub fn tests(&self, id: &str, name: &str) -> String {
        Self::filled(self.5, id, name)
    }

    pub fn write(&self, folder: &Path, name: &str) -> io::Result<String> {
        let id = slug(name);
        if folder.join(MANIFEST).exists() {
            return Err(io::Error::other(format!(
                "{} already holds a plugin",
                folder.display()
            )));
        }
        fs::create_dir_all(folder)?;
        let manifest = serde_json::to_string_pretty(&self.manifest(&id, name))?;
        fs::write(folder.join(MANIFEST), manifest + "\n")?;
        fs::write(folder.join(self.language().file()), self.code(&id, name))?;
        if self.language().runtime() == Runtime::Embedded {
            fs::write(folder.join(TESTS), self.tests(&id, name))?;
        }
        Ok(id)
    }
}

inventory::collect!(Template);

pub fn all() -> Vec<&'static Template> {
    let mut all: Vec<_> = inventory::iter::<Template>.into_iter().collect();
    all.sort_by_key(|template| template.kind());
    all
}

pub fn find(kind: &str) -> Option<&'static Template> {
    inventory::iter::<Template>
        .into_iter()
        .find(|template| template.kind() == kind)
}

pub fn slug(name: &str) -> String {
    let dashed: String = name
        .trim()
        .chars()
        .map(|c| match c.is_ascii_alphanumeric() {
            true => c.to_ascii_lowercase(),
            false => '-',
        })
        .collect();
    dashed
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

inventory::submit! {
    Template(
        "source",
        "Opens a new file format",
        "sources",
        r#"{ "extensions": ["{extension}"], "function": "read", "title": "{name} files" }"#,
        r#"fn read(text) {
    let rows = [];
    for line in text.split("\n") {
        let line = line;
        line.trim();
        if line != "" { rows.push(line.split(";")); }
    }
    let names = rows.remove(0);
    table_of(names, rows)
}
"#,
        r#"fn test_reads_the_header_and_every_row() {
    let table = read("region;sales\nNorth;2\nSouth;5\n");
    expect(table.rows == 2, "two rows");
    expect(table.columns[1] == "sales", "the second column is sales");
}
"#,
        "rhai",
    )
}

inventory::submit! {
    Template(
        "transform",
        "Adds a script verb",
        "transforms",
        r#"{ "function": "double", "title": "table.double(\"column\")", "description": "Doubles a numeric column" }"#,
        r#"fn double(name) {
    this.map(name, |v| v * 2.0);
}
"#,
        r#"fn test_doubles_every_value() {
    let table = table_of(["sales"], [[1.5], [4.0]]);
    table.double("sales");
    expect(table.column("sales")[0] == 3.0, "1.5 doubled is 3");
}
"#,
        "rhai",
    )
}

inventory::submit! {
    Template(
        "exporter",
        "Saves a new file format",
        "exporters",
        r#"{ "extension": "{extension}", "function": "write", "title": "{name}" }"#,
        r#"fn write(table) {
    let names = table.columns;
    let out = "";
    for name in names { out += name + "\t"; }
    out += "\n";
    for row in 0..table.rows {
        for name in names { out += `${table.column(name)[row]}` + "\t"; }
        out += "\n";
    }
    out
}
"#,
        r#"fn test_writes_a_header_line() {
    let text = write(table_of(["region", "sales"], [["North", 2]]));
    expect(text.starts_with("region\tsales"), "the header comes first");
}
"#,
        "rhai",
    )
}

inventory::submit! {
    Template(
        "command",
        "Adds a command to the palette and the Data menu",
        "commands",
        r#"{ "function": "tidy", "title": "Lowercase every text column" }"#,
        r#"fn tidy() {
    for name in this.columns { this.lower(name); }
}
"#,
        r#"fn test_lowercases_text() {
    let table = table_of(["region"], [["NORTH"], ["South"]]);
    table.tidy();
    expect(table.column("region")[0] == "north", "NORTH becomes north");
}
"#,
        "rhai",
    )
}

inventory::submit! {
    Template(
        "python",
        "Adds a script verb written in Python with pandas",
        "transforms",
        r#"{ "function": "zscore", "title": "table.zscore(\"column\")", "description": "Standardises a numeric column with pandas" }"#,
        r#"import pandas as pd


def zscore(frame: pd.DataFrame, name: str) -> pd.DataFrame:
    column = frame[name]
    frame[name] = (column - column.mean()) / column.std(ddof=0)
    return frame
"#,
        "",
        "python",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_template_writes_a_plugin_that_passes_its_own_tests() {
        let root = std::env::temp_dir().join(format!("sera-templates-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert_eq!(slug("  My Fancy Format!"), "my-fancy-format");
        all().into_iter().for_each(|template| {
            let folder = root.join(template.kind());
            let id = template.write(&folder, "Sample Kit").unwrap();
            assert_eq!(id, "sample-kit");
            let report = super::super::check::check(&folder).unwrap();
            let embedded = template.language().runtime() == Runtime::Embedded;
            assert!(
                report.outcomes.is_empty() != embedded && report.passed(),
                "{}: {:?}",
                template.kind(),
                report.outcomes
            );
            assert!(template.write(&folder, "Sample Kit").is_err());
        });
        assert!(find("transform").is_some() && find("nope").is_none());
    }
}
