use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use svg2pdf::{
    usvg::{fontdb::Database, Options, Tree},
    ConversionOptions, PageOptions,
};

use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Source, Trace},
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

const SANS: &[&str] = &[
    "Segoe UI",
    "Arial",
    "Helvetica",
    "Liberation Sans",
    "DejaVu Sans",
    "Noto Sans",
    "Cantarell",
];

fn installed(fonts: &Database) -> Option<String> {
    let families = || {
        fonts
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name))
    };
    SANS.iter()
        .find(|wanted| families().any(|name| name == *wanted))
        .map(|name| name.to_string())
        .or_else(|| families().next().cloned())
}

fn fonts() -> Arc<Database> {
    static FONTS: OnceLock<Arc<Database>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let mut fonts = Database::new();
            fonts.load_system_fonts();
            if let Some(name) = installed(&fonts) {
                fonts.set_sans_serif_family(name);
            }
            Arc::new(fonts)
        })
        .clone()
}

pub fn render_pdf(svg: &str) -> Result<Vec<u8>, Fault> {
    let options = Options {
        fontdb: fonts(),
        ..Options::default()
    };
    let tree = Tree::from_str(svg, &options).map_err(|e| Fault::new(format!("svg: {e}")))?;
    svg2pdf::to_pdf(&tree, ConversionOptions::default(), PageOptions::default())
        .map_err(|e| Fault::new(format!("pdf: {e}")))
}

fn pdf(_: &Studio, args: &Value) -> Result<Value, Fault> {
    write(
        arg(args, "path")?,
        &render_pdf(&arg::<String>(args, "svg")?)?,
    )
}

inventory::submit! { Endpoint("export.text", text) }
inventory::submit! { Endpoint("export.bytes", bytes) }
inventory::submit! { Endpoint("export.pdf", pdf) }
inventory::submit! { Trace("export.text", "chart.export", Source::Result("/path")) }
inventory::submit! { Trace("export.bytes", "chart.export", Source::Result("/path")) }
inventory::submit! { Trace("export.pdf", "chart.export", Source::Result("/path")) }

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

    #[test]
    fn renders_a_vector_pdf_sized_like_the_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="300"><style>.bar{fill:#4f7cff}</style><rect class="bar" x="20" y="40" width="80" height="200"/><text x="20" y="30" font-family="sans-serif" font-size="16">Revenue</text></svg>"##;
        let pdf = render_pdf(svg).unwrap();
        let text = String::from_utf8_lossy(&pdf);
        assert!(pdf.starts_with(b"%PDF-"));
        assert!(text.contains("/MediaBox [0 0 400 300]"));
        assert!(text.contains("/FontFile2") || text.contains("/FontFile3"));
        assert!(render_pdf("<svg").is_err());
    }

    #[test]
    fn maps_sans_serif_to_an_installed_family() {
        let fonts = fonts();
        let name = installed(&fonts).unwrap();
        assert!(fonts
            .faces()
            .any(|face| face.families.iter().any(|(family, _)| *family == name)));
    }
}
