mod catalog;

use std::path::PathBuf;

pub struct Sample(
    pub &'static str,
    pub &'static str,
    pub &'static str,
    pub &'static str,
);

impl Sample {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn summary(&self) -> &'static str {
        self.2
    }

    pub fn contents(&self) -> &'static str {
        self.3
    }

    pub fn materialize(&self) -> std::io::Result<PathBuf> {
        let dir = std::env::temp_dir().join("sera-desktop").join("samples");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.csv", self.id()));
        let fresh = std::fs::read_to_string(&path).is_ok_and(|on_disk| on_disk == self.contents());
        if !fresh {
            std::fs::write(&path, self.contents())?;
        }
        Ok(path)
    }
}

inventory::collect!(Sample);

pub fn all() -> impl Iterator<Item = &'static Sample> {
    inventory::iter::<Sample>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Sample> {
    all().find(|s| s.id() == id)
}
