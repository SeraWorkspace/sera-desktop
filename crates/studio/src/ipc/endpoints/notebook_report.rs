use std::path::PathBuf;

use serde_json::{json, Value};

use super::{export::render_pages, notebooks::name};
use crate::{
    ipc::{arg, Endpoint, Fault},
    journal::{Kind, Source, Trace},
    Studio,
};

type Render = fn(&Value) -> Result<Vec<u8>, Fault>;

const FORMATS: [(&str, Render); 2] = [
    ("html", |args| Ok(arg::<String>(args, "html")?.into_bytes())),
    ("pdf", |args| {
        render_pages(&arg::<Vec<String>>(args, "pages")?)
    }),
];

fn report(_: &Studio, args: &Value) -> Result<Value, Fault> {
    let target: PathBuf = arg(args, "target")?;
    let format: String = arg(args, "format")?;
    let (_, render) = FORMATS
        .iter()
        .find(|(id, _)| *id == format)
        .ok_or_else(|| Fault::new(format!("reports are saved as HTML or PDF, not {format}")))?;
    let bytes = render(args)?;
    std::fs::write(&target, &bytes)?;
    Ok(json!({ "path": target, "file": name(&target), "format": format, "bytes": bytes.len() }))
}

inventory::submit! { Endpoint("notebooks.report", report) }
inventory::submit! { Kind("notebook.report", "Exported a notebook report") }
inventory::submit! { Trace("notebooks.report", "notebook.report", Source::Result("/file")) }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::dispatch;

    const PAGE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="595" height="842"><rect width="595" height="842" fill="white"/><rect x="50" y="50" width="200" height="80" fill="steelblue"/></svg>"#;

    #[test]
    fn saves_html_and_multi_page_pdf_reports() {
        let dir = std::env::temp_dir().join(format!("sera-report-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let studio = Studio::default();
        let html = dir.join("review.html");
        let saved = dispatch(
            &studio,
            "notebooks.report",
            &json!({ "target": html, "format": "html", "html": "<h1>Review</h1>" }),
        )
        .unwrap();
        assert_eq!(saved["file"], "review.html");
        assert_eq!(std::fs::read_to_string(&html).unwrap(), "<h1>Review</h1>");
        let pdf = dir.join("review.pdf");
        dispatch(
            &studio,
            "notebooks.report",
            &json!({ "target": pdf, "format": "pdf", "pages": [PAGE, PAGE, PAGE] }),
        )
        .unwrap();
        let bytes = std::fs::read(&pdf).unwrap();
        assert!(bytes.starts_with(b"%PDF"));
        let text = String::from_utf8_lossy(&bytes);
        assert_eq!(
            text.matches("/Type /Page").count() - text.matches("/Type /Pages").count(),
            3
        );
        assert!(dispatch(
            &studio,
            "notebooks.report",
            &json!({ "target": pdf, "format": "pdf", "pages": [] })
        )
        .is_err());
        assert!(dispatch(
            &studio,
            "notebooks.report",
            &json!({ "target": pdf, "format": "docx" })
        )
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
