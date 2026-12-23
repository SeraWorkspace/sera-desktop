use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Once, RwLock,
    },
    thread,
    time::{Duration, Instant},
};

use serde_json::json;

use sera_desktop_core::{
    plugin::{
        language::{self, fault, Answer, Call},
        Plugin,
    },
    script::Fault,
    sink, source,
    store::Table,
};

const LANGUAGE: &str = "python";
const RUNNER: (&str, &str) = ("plugin.py", include_str!("plugin.py"));
const GIVEN: [&str; 2] = ["given.txt", "given.csv"];
const ARGUMENTS: &str = "arguments.json";
const OUTPUT: &str = "output";
const TABLE: &str = "result.csv";
const TEXT: &str = "result.txt";
const TIMEOUT: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_millis(25);

static INTERPRETER: RwLock<String> = RwLock::new(String::new());
static HOSTED: Once = Once::new();
static RUNS: AtomicUsize = AtomicUsize::new(0);

pub fn attach(interpreter: String) {
    *INTERPRETER
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = interpreter;
    HOSTED.call_once(|| language::host(LANGUAGE, Box::new(run)));
}

pub fn interpreter() -> String {
    let chosen = INTERPRETER
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    match chosen.is_empty() {
        true => crate::python::interpreter().to_owned(),
        false => chosen,
    }
}

fn failed(error: impl ToString) -> Fault {
    fault(error.to_string(), None)
}

fn csv(table: &Table) -> Result<Vec<u8>, Fault> {
    sink::find("csv")
        .ok_or_else(|| failed("no csv writer"))?
        .bytes(table)
        .map_err(failed)
}

fn explained(stderr: &str) -> Fault {
    let line = stderr
        .lines()
        .rev()
        .find(|line| line.contains("main.py\", line "))
        .and_then(|line| line.split("line ").nth(1))
        .and_then(|rest| rest.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|digits| digits.parse().ok());
    let message = stderr
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("the Python plugin stopped without a message");
    fault(message, line)
}

fn wait(mut child: std::process::Child) -> Result<bool, Fault> {
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(failed)? {
            return Ok(status.success());
        }
        if started.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(failed(format!(
                "stopped after {} seconds",
                TIMEOUT.as_secs()
            )));
        }
        thread::sleep(POLL);
    }
}

fn within(folder: &Path, plugin: &Plugin, function: &str, call: Call<'_>) -> Result<Answer, Fault> {
    let output = folder.join(OUTPUT);
    fs::create_dir_all(&output).map_err(failed)?;
    let mode = call.mode();
    let (given, bytes, arguments) = match call {
        Call::Read(text) => (GIVEN[0], text.as_bytes().to_vec(), json!([])),
        Call::Apply(table, args) => (GIVEN[1], csv(table)?, json!(args)),
        Call::Export(table) => (GIVEN[1], csv(table)?, json!([])),
    };
    [
        (RUNNER.0, RUNNER.1.as_bytes().to_vec()),
        (given, bytes),
        (ARGUMENTS, arguments.to_string().into_bytes()),
    ]
    .iter()
    .try_for_each(|(name, content)| fs::write(folder.join(name), content))
    .map_err(failed)?;
    let child = Command::new(interpreter())
        .arg(folder.join(RUNNER.0))
        .arg(&plugin.folder)
        .arg(function)
        .arg(mode)
        .arg(folder.join(given))
        .arg(folder.join(ARGUMENTS))
        .arg(&output)
        .arg(&plugin.manifest.environment.frame)
        .current_dir(&plugin.folder)
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(folder.join("stderr.txt")).map_err(failed)?)
        .spawn()
        .map_err(|error| failed(format!("could not start {}: {error}", interpreter())))?;
    if !wait(child)? {
        return Err(explained(
            &fs::read_to_string(folder.join("stderr.txt")).unwrap_or_default(),
        ));
    }
    match output.join(TEXT).is_file() {
        true => fs::read_to_string(output.join(TEXT))
            .map(Answer::Text)
            .map_err(failed),
        false => source::open(&output.join(TABLE))
            .map(Answer::Table)
            .map_err(failed),
    }
}

fn run(plugin: &Plugin, function: &str, call: Call<'_>) -> Result<Answer, Fault> {
    let folder = std::env::temp_dir().join(format!(
        "sera-plugin-python-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::SeqCst)
    ));
    let answer = within(&folder, plugin, function, call);
    let _ = fs::remove_dir_all(&folder);
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use sera_desktop_core::{
        plugin::{self, MANIFEST},
        script::{run as play, Limits, Script},
    };

    fn ready() -> bool {
        Command::new(crate::python::interpreter())
            .args(["-c", "import pandas"])
            .output()
            .is_ok_and(|out| out.status.success())
    }

    #[test]
    fn a_python_plugin_reads_transforms_and_saves_with_pandas() {
        if !ready() {
            return;
        }
        let folder =
            std::env::temp_dir().join(format!("sera-python-plugin-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join(MANIFEST),
            r#"{ "id": "py-pipes", "name": "Py pipes", "version": "1.0.0", "api": "^2", "capabilities": ["python"],
                "sources": [{ "extensions": ["pypipes"], "function": "read" }],
                "transforms": [{ "function": "scale" }],
                "commands": [{ "function": "tidy" }],
                "exporters": [{ "extension": "pypipes", "function": "write" }] }"#,
        )
        .unwrap();
        fs::write(
            folder.join("main.py"),
            "import io\nimport pandas as pd\n\n\ndef read(text):\n    return pd.read_csv(io.StringIO(text), sep='|')\n\n\ndef scale(frame, name, by):\n    frame[name] = frame[name] * by\n    return frame\n\n\ndef tidy(frame):\n    frame['region'] = frame['region'].str.lower()\n    return frame\n\n\ndef write(frame):\n    return frame.to_csv(sep='|', index=False)\n",
        )
        .unwrap();
        attach(crate::python::interpreter().to_owned());
        plugin::install(
            plugin::Plugin::load(&folder)
                .unwrap()
                .grant(&["python".into()]),
        );
        let file = folder.join("sales.pypipes");
        fs::write(&file, "region|sales\nNORTH|2\nSouth|5\n").unwrap();
        let table = source::open(&file).unwrap();
        assert_eq!(table.shape(), (2, 2));
        let step = Script {
            name: "x".into(),
            code: "table.scale(\"sales\", 10); table.tidy();".into(),
            enabled: true,
        };
        let changed = play(&table, &[step], Limits::default()).table.unwrap();
        assert_eq!(
            changed.row(0).map(|c| c.to_string()).collect::<Vec<_>>(),
            ["north", "20"]
        );
        let written = sink::find("pypipes").unwrap().bytes(&changed).unwrap();
        assert!(String::from_utf8(written)
            .unwrap()
            .starts_with("region|sales"));
        fs::write(
            folder.join("main.py"),
            "import pandas as pd\n\n\ndef read(text):\n    raise ValueError('no pipes here')\n\n\ndef scale(frame, name, by):\n    return frame\n\n\ndef tidy(frame):\n    return frame\n\n\ndef write(frame):\n    return ''\n",
        )
        .unwrap();
        let error = source::open(&file).unwrap_err().to_string();
        assert!(
            error.contains("no pipes here") && error.contains("line 5"),
            "{error}"
        );
        plugin::uninstall("py-pipes");
    }
}
