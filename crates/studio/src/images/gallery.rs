use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
};

use serde_json::{Map, Value};

use sera_desktop_core::{
    chart::{sample, Catalog},
    Fingerprint,
};

pub const FOLDER: &str = "gallery";
const EXTENSION: &str = "svg";
const JOIN: char = '~';
const MARK: char = '-';
const LIMIT: usize = 1 << 20;

pub type Tiles = BTreeMap<String, String>;

pub fn tile(family: &str, variant: &str) -> String {
    format!("{family}{JOIN}{variant}")
}

fn named(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | MARK | JOIN))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shelf {
    pub catalog: Fingerprint,
    pub theme: Fingerprint,
}

impl Shelf {
    pub fn new<T: std::hash::Hash + ?Sized>(catalog: &T, theme: &str) -> Self {
        Self {
            catalog: Fingerprint::of(catalog),
            theme: Fingerprint::of(theme),
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        let (catalog, theme) = name.split_once(MARK)?;
        let read = |hex: &str| u64::from_str_radix(hex, 16).ok().map(Fingerprint);
        Some(Self {
            catalog: read(catalog)?,
            theme: read(theme)?,
        })
    }

    pub fn name(&self) -> String {
        format!("{}{MARK}{}", self.catalog, self.theme)
    }
}

pub struct Gallery(PathBuf);

impl Gallery {
    pub fn new(root: &Path) -> Self {
        Self(root.join(FOLDER))
    }

    fn shelf(&self, shelf: &Shelf) -> PathBuf {
        self.0.join(shelf.name())
    }

    fn prune(&self, kept: &Shelf) {
        let Ok(entries) = fs::read_dir(&self.0) else {
            return;
        };
        entries
            .flatten()
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                Shelf::parse(&name).map_or(true, |shelf| shelf.catalog != kept.catalog)
            })
            .for_each(|entry| drop(fs::remove_dir_all(entry.path())));
    }

    pub fn open(&self, shelf: &Shelf) -> Tiles {
        self.prune(shelf);
        let Ok(entries) = fs::read_dir(self.shelf(shelf)) else {
            return Tiles::new();
        };
        entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == EXTENSION))
            .filter_map(|path| {
                let id = path.file_stem()?.to_str()?.to_owned();
                named(&id).then_some(())?;
                Some((id, fs::read_to_string(&path).ok()?))
            })
            .collect()
    }

    pub fn keep(&self, shelf: &Shelf, tiles: &Tiles) -> io::Result<usize> {
        let folder = self.shelf(shelf);
        fs::create_dir_all(&folder)?;
        tiles
            .iter()
            .filter(|(id, svg)| named(id) && svg.len() <= LIMIT && svg.contains("<svg"))
            .try_fold(0, |kept, (id, svg)| {
                let file = folder.join(format!("{id}.{EXTENSION}"));
                let staging = file.with_extension(format!("{}.tmp", std::process::id()));
                fs::write(&staging, svg)?;
                fs::rename(staging, file)?;
                Ok(kept + 1)
            })
    }
}

pub fn samples(catalog: &Catalog) -> BTreeMap<String, Map<String, Value>> {
    catalog
        .families
        .iter()
        .flat_map(|family| family.variants.iter().map(move |v| (family, v)))
        .filter(|(_, variant)| catalog.example(variant).map_or(true, Map::is_empty))
        .map(|(family, variant)| {
            (
                tile(&family.id, &variant.key),
                sample(catalog.params(variant)),
            )
        })
        .filter(|(_, kwargs)| !kwargs.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("sera-gallery-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn keeps_previews_per_shelf_and_reads_them_back() {
        let folder = root("keep");
        let gallery = Gallery::new(&folder);
        let shelf = Shelf::new("2.8.9", "dark");
        let tiles = Tiles::from([
            (tile("bar", "stacked"), "<svg/>".to_owned()),
            ("../escape".to_owned(), "<svg/>".to_owned()),
            (tile("line", "basic"), "not a picture".to_owned()),
        ]);
        assert_eq!(gallery.keep(&shelf, &tiles).unwrap(), 1);
        let opened = gallery.open(&shelf);
        assert_eq!(opened.keys().collect::<Vec<_>>(), ["bar~stacked"]);
        assert!(gallery.open(&Shelf::new("2.8.9", "light")).is_empty());
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_new_library_drops_the_old_previews_but_keeps_other_themes() {
        let folder = root("prune");
        let gallery = Gallery::new(&folder);
        let old = Shelf::new("2.8.8", "dark");
        let light = Shelf::new("2.8.9", "light");
        let dark = Shelf::new("2.8.9", "dark");
        let svg = Tiles::from([(tile("bar", "basic"), "<svg/>".to_owned())]);
        gallery.keep(&old, &svg).unwrap();
        gallery.keep(&light, &svg).unwrap();
        gallery.open(&dark);
        assert!(!gallery.shelf(&old).exists());
        assert!(gallery.shelf(&light).exists());
        assert_eq!(Shelf::parse(&dark.name()), Some(dark));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn variants_without_a_demo_get_sample_data() {
        let mut catalog = Catalog::engine().clone();
        let family = catalog.families[0].clone();
        let variant = &family.variants[0];
        catalog.examples[variant.example] = Map::new();
        let filled = samples(&catalog);
        let kwargs = &filled[&tile(&family.id, &variant.key)];
        assert!(catalog
            .params(variant)
            .iter()
            .filter(|param| param.required)
            .all(|param| kwargs.contains_key(&param.name)));
        assert!(samples(Catalog::engine()).is_empty());
    }
}
