use std::path::{Path, PathBuf};

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::{ipc::Fault, Settings};

const FOLDER: &str = "pictures";
const SCHEME: &str = "picture:";
const LIMIT: usize = 48 * 1024 * 1024;

pub struct Format(pub &'static str, pub &'static str);

const FORMATS: [Format; 7] = [
    Format("png", "image/png"),
    Format("jpg", "image/jpeg"),
    Format("jpeg", "image/jpeg"),
    Format("gif", "image/gif"),
    Format("webp", "image/webp"),
    Format("avif", "image/avif"),
    Format("svg", "image/svg+xml"),
];

impl Format {
    fn of_mime(mime: &str) -> Option<&'static Self> {
        FORMATS.iter().find(|format| format.1 == mime)
    }

    fn of_name(name: &str) -> Option<&'static Self> {
        let extension = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
        FORMATS.iter().find(|format| format.0 == extension)
    }
}

pub struct Picture(pub &'static Format, pub Vec<u8>);

impl Picture {
    pub fn from_url(url: &str) -> Result<Self, Fault> {
        let (head, data) = url
            .strip_prefix("data:")
            .and_then(|rest| rest.split_once(','))
            .ok_or_else(|| Fault::new("a picture must be a data URL"))?;
        let mime = head
            .strip_suffix(";base64")
            .ok_or_else(|| Fault::new("a picture must be base64 encoded"))?;
        let format = Format::of_mime(mime)
            .ok_or_else(|| Fault::new(format!("{mime} is not a supported picture")))?;
        let bytes = STANDARD
            .decode(data.trim())
            .map_err(|e| Fault::new(format!("picture: {e}")))?;
        Self::sized(format, bytes)
    }

    pub fn from_path(path: &Path) -> Result<Self, Fault> {
        let format = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(Format::of_name)
            .and_then(|format| Format::of_mime(format.1))
            .ok_or_else(|| Fault::new("pick a PNG, JPEG, GIF, WebP, AVIF or SVG picture"))?;
        let bytes = std::fs::read(path)?;
        Self::sized(format, bytes)
    }

    fn sized(format: &'static Format, bytes: Vec<u8>) -> Result<Self, Fault> {
        match bytes.len() {
            0 => Err(Fault::new("the picture is empty")),
            size if size > LIMIT => Err(Fault::new("the picture is larger than 48 MB")),
            _ => Ok(Self(format, bytes)),
        }
    }

    pub fn url(&self) -> String {
        format!("data:{};base64,{}", self.0 .1, STANDARD.encode(&self.1))
    }

    pub fn name(&self) -> String {
        let digest = Sha256::digest(&self.1);
        let hex: String = digest[..10].iter().map(|b| format!("{b:02x}")).collect();
        format!("{hex}.{}", self.0 .0)
    }
}

pub struct Gallery(pub PathBuf);

impl Gallery {
    pub fn of(settings: &Settings) -> Self {
        Self(settings.directory().join(FOLDER))
    }

    pub fn reference(name: &str) -> String {
        format!("{SCHEME}{name}")
    }

    fn named(reference: &str) -> Option<&str> {
        reference
            .strip_prefix(SCHEME)
            .filter(|name| Format::of_name(name).is_some())
            .filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.'))
    }

    pub fn keep(&self, picture: &Picture) -> Result<String, Fault> {
        let name = picture.name();
        let path = self.0.join(&name);
        if !path.is_file() {
            std::fs::create_dir_all(&self.0)?;
            std::fs::write(path, &picture.1)?;
        }
        Ok(Self::reference(&name))
    }

    pub fn read(&self, reference: &str) -> Result<Picture, Fault> {
        let name = Self::named(reference)
            .ok_or_else(|| Fault::new("this picture is not in the gallery"))?;
        let format = Format::of_name(name).ok_or_else(|| Fault::new("unknown picture format"))?;
        let bytes = std::fs::read(self.0.join(name))
            .map_err(|_| Fault::new("this picture is no longer on the disk"))?;
        Ok(Picture(format, bytes))
    }

    pub fn absorb(&self, values: &mut Map<String, Value>) -> Result<(), Fault> {
        for value in values.values_mut() {
            if let Some(url) = value
                .as_str()
                .filter(|text| text.starts_with("data:image/"))
            {
                *value = Value::String(self.keep(&Picture::from_url(url)?)?);
            }
        }
        Ok(())
    }

    pub fn inline(&self, values: &mut Map<String, Value>) {
        for value in values.values_mut() {
            if let Some(picture) = value
                .as_str()
                .filter(|text| Self::named(text).is_some())
                .and_then(|reference| self.read(reference).ok())
            {
                *value = Value::String(picture.url());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const GIF: &str = "data:image/gif;base64,R0lGODlhAQABAAAAACw=";

    #[test]
    fn keeps_reads_absorbs_and_inlines_pictures() {
        let dir = std::env::temp_dir().join(format!("sera-pictures-{}", std::process::id()));
        let gallery = Gallery(dir.clone());
        let picture = Picture::from_url(GIF).unwrap();
        let reference = gallery.keep(&picture).unwrap();
        assert!(reference.starts_with(SCHEME) && reference.ends_with(".gif"));
        assert_eq!(gallery.read(&reference).unwrap().url(), GIF);
        let mut values = json!({ "backdrop": GIF, "backdropBlur": 4 })
            .as_object()
            .unwrap()
            .clone();
        gallery.absorb(&mut values).unwrap();
        assert_eq!(values["backdrop"], json!(reference));
        gallery.inline(&mut values);
        assert_eq!(values["backdrop"], json!(GIF));
        assert!(gallery.read("picture:../settings.json").is_err());
        assert!(Picture::from_url("data:text/html;base64,PGI+").is_err());
        assert!(Picture::from_url("data:image/png;base64,").is_err());
        std::fs::remove_dir_all(dir).ok();
    }
}
