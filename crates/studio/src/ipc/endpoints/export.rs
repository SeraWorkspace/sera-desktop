use std::path::PathBuf;

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};

use crate::{
    ipc::{arg, Endpoint, Fault},
    Studio,
};

fn write(path: PathBuf, bytes: &[u8]) -> Result<Value, Fault> {
    std::fs::write(&path, bytes)?;
    Ok(json!({ "path": path, "bytes": bytes.len() }))
}

fn text(_: &Studio, args: &Value) -> Result<Value, Fault> {
    write(arg(args, "path")?, arg::<String>(args, "text")?.as_bytes())
}

fn bytes(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let encoded: String = arg(args, "base64")?;
    let decoded = STANDARD
        .decode(encoded.trim())
        .map_err(|e| Fault::new(format!("base64: {e}")))?;
    write(arg(args, "path")?, &decoded)
}

inventory::submit! { Endpoint("export.text", text) }
inventory::submit! { Endpoint("export.bytes", bytes) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    #[test]
    fn writes_text_and_decoded_bytes() {
        let dir = std::env::temp_dir().join(format!("sera-export-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        let svg = dir.join("chart.svg");
        let saved = dispatch(
            &studio,
            "export.text",
            &json!({ "path": svg, "text": "<svg/>" }),
        )
        .unwrap();
        assert_eq!(saved["bytes"], json!(6));
        let png = dir.join("chart.png");
        dispatch(
            &studio,
            "export.bytes",
            &json!({ "path": png, "base64": "iVBORw0KGgo=" }),
        )
        .unwrap();
        assert_eq!(std::fs::read(&png).unwrap(), b"\x89PNG\r\n\x1a\n");
        assert!(dispatch(
            &studio,
            "export.bytes",
            &json!({ "path": png, "base64": "%%" })
        )
        .is_err());
    }
}
