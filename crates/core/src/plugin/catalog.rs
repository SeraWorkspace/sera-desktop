use std::{
    collections::HashSet,
    path::{Component, Path},
};

use semver::{Version, VersionReq};

use super::{
    archive, capability,
    manifest::{identifier, range, Doc},
    Manifest, Problem, API,
};

pub const INDEX: &str = "index.json";
pub const FORMAT: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    New,
    Installed,
    Update,
    Newer,
    Incompatible,
}

impl Standing {
    pub fn name(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Installed => "installed",
            Self::Update => "update",
            Self::Newer => "newer",
            Self::Incompatible => "incompatible",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Listing {
    pub id: String,
    pub name: String,
    pub version: Version,
    pub api: Option<VersionReq>,
    pub description: String,
    pub author: String,
    pub license: String,
    pub homepage: String,
    pub icon: String,
    pub category: String,
    pub keywords: Vec<String>,
    pub capabilities: Vec<String>,
    pub screenshots: Vec<String>,
    pub download: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Catalog {
    pub listings: Vec<Listing>,
}

fn web(address: &str) -> bool {
    address.starts_with("https://")
}

fn relative(address: &str) -> bool {
    !address.is_empty()
        && !address.contains(':')
        && Path::new(address)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
}

fn reachable(address: &str) -> bool {
    web(address) || relative(address)
}

pub fn resolve(index: &str, address: &str) -> String {
    if !relative(address) {
        return address.to_owned();
    }
    match web(index) {
        true => format!(
            "{}/{address}",
            index.rsplit_once('/').map_or(index, |(folder, _)| folder)
        ),
        false => Path::new(index)
            .parent()
            .unwrap_or(Path::new(""))
            .join(address)
            .to_string_lossy()
            .into_owned(),
    }
}

fn digest(text: &str) -> bool {
    text.len() == 64 && text.chars().all(|c| c.is_ascii_hexdigit())
}

impl Listing {
    fn parse(doc: &Doc, at: &str) -> Result<Self, Problem> {
        let field = |name: &str| format!("{at}/{name}");
        let text = |name: &str| doc.text(&field(name));
        let id = text("id");
        if !identifier(&id) {
            return Err(doc.problem(
                &field("id"),
                format!("`{id}` is not an id, use lowercase letters, digits and -"),
            ));
        }
        let name = text("name");
        if name.is_empty() {
            return Err(doc.problem(&field("name"), format!("{id} needs a name")));
        }
        let version = Version::parse(&text("version")).map_err(|error| {
            doc.problem(
                &field("version"),
                format!("`{}` is not a version like 1.0.0, {error}", text("version")),
            )
        })?;
        let download = text("download");
        if !reachable(&download) || !download.ends_with(&format!(".{}", archive::EXTENSION)) {
            return Err(doc.problem(
                &field("download"),
                format!(
                    "`{download}` must be an https address or a path next to {INDEX} of a .{} archive",
                    archive::EXTENSION
                ),
            ));
        }
        let sha256 = text("sha256").to_ascii_lowercase();
        if !digest(&sha256) {
            return Err(doc.problem(
                &field("sha256"),
                "must be the 64 hexadecimal digits printed by sera-desktop plugin pack",
            ));
        }
        let capabilities = doc.texts(&field("capabilities"));
        if let Some(at) = capabilities
            .iter()
            .position(|id| capability::find(id).is_none())
        {
            return Err(doc.problem(
                &format!("{}/{at}", field("capabilities")),
                format!("no capability named `{}`", capabilities[at]),
            ));
        }
        let screenshots = doc.texts(&field("screenshots"));
        let icon = text("icon");
        if let Some(address) = screenshots
            .iter()
            .chain((!icon.is_empty()).then_some(&icon))
            .find(|address| !reachable(address))
        {
            return Err(doc.problem(at, format!("`{address}` must be an https address")));
        }
        Ok(Self {
            api: range(doc, &field("api"))?,
            description: text("description"),
            author: text("author"),
            license: text("license"),
            homepage: text("homepage"),
            icon,
            category: text("category"),
            keywords: doc.texts(&field("keywords")),
            capabilities,
            screenshots,
            download,
            sha256,
            version,
            name,
            id,
        })
    }

    pub fn compatible(&self) -> bool {
        self.api.as_ref().map_or(true, |api| api.matches(&API))
    }

    pub fn standing(&self, installed: Option<&str>) -> Standing {
        let Some(installed) = installed else {
            return match self.compatible() {
                true => Standing::New,
                false => Standing::Incompatible,
            };
        };
        match super::loose(installed).cmp(&self.version) {
            std::cmp::Ordering::Less if !self.compatible() => Standing::Incompatible,
            std::cmp::Ordering::Less => Standing::Update,
            std::cmp::Ordering::Equal => Standing::Installed,
            std::cmp::Ordering::Greater => Standing::Newer,
        }
    }

    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        query.is_empty()
            || [
                &self.id,
                &self.name,
                &self.description,
                &self.author,
                &self.category,
            ]
            .iter()
            .any(|field| field.to_lowercase().contains(&query))
            || self
                .keywords
                .iter()
                .any(|word| word.to_lowercase().contains(&query))
    }

    pub fn verify(&self, bytes: &[u8]) -> Result<(), Problem> {
        let found = archive::sha256(bytes);
        if found != self.sha256 {
            return Err(Problem::new(
                INDEX,
                None,
                &format!("{}.sha256", self.id),
                format!(
                    "the downloaded archive has the checksum {found}, the catalog lists {}",
                    self.sha256
                ),
            ));
        }
        Ok(())
    }

    pub fn agrees(&self, manifest: &Manifest) -> Result<(), Problem> {
        let differs = |field: &str, listed: &str, packed: &str| {
            Err(Problem::new(
                INDEX,
                None,
                &format!("{}.{field}", self.id),
                format!("the catalog lists {listed}, the archive holds {packed}"),
            ))
        };
        if manifest.id != self.id {
            return differs("id", &self.id, &manifest.id);
        }
        if super::loose(&manifest.version) != self.version {
            return differs("version", &self.version.to_string(), &manifest.version);
        }
        match manifest
            .capabilities
            .iter()
            .find(|wanted| !self.capabilities.contains(wanted))
        {
            Some(hidden) => differs("capabilities", &self.capabilities.join(", "), hidden),
            None => Ok(()),
        }
    }
}

impl Catalog {
    pub fn parse(json: &str) -> Result<Self, Problem> {
        let doc = Doc::read(INDEX, json)?;
        if !doc.value("").is_object() {
            return Err(doc.problem("", "index.json must hold an object"));
        }
        if let Some(format) = doc.number("/format").filter(|f| *f as u64 > FORMAT) {
            return Err(doc.problem(
                "/format",
                format!("catalog format {format} is newer than this Sera Desktop reads ({FORMAT}), update the app"),
            ));
        }
        let listings = doc.each("/plugins", Listing::parse)?;
        let mut seen = HashSet::new();
        if let Some(at) = listings
            .iter()
            .position(|listing| !seen.insert(listing.id.as_str()))
        {
            return Err(doc.problem(
                &format!("/plugins/{at}/id"),
                format!("{} is listed twice", listings[at].id),
            ));
        }
        Ok(Self { listings })
    }

    pub fn find(&self, id: &str) -> Option<&Listing> {
        self.listings.iter().find(|listing| listing.id == id)
    }

    pub fn categories(&self) -> Vec<&str> {
        let mut found: Vec<&str> = self
            .listings
            .iter()
            .map(|listing| listing.category.as_str())
            .filter(|category| !category.is_empty())
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn index(entry: &str) -> String {
        format!(
            r#"{{
  "format": 1,
  "plugins": [
    {{
      "id": "pipe-tables",
      "name": "Pipe tables",
      "version": "1.1.0",
      "api": "^2",
      "category": "Formats",
      "keywords": ["pipes", "markdown"],
      "capabilities": ["files"],
      "download": "https://example.com/pipe-tables-1.1.0.seraplugin",
      "sha256": "{SHA}"
    }}{entry}
  ]
}}"#
        )
    }

    #[test]
    fn reads_listings_with_their_standing() {
        let catalog = Catalog::parse(&index(
            r#", { "id": "rates", "name": "Rates", "version": "0.2.0", "api": "^3", "category": "Finance", "download": "https://example.com/rates.seraplugin", "sha256": "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD" }"#,
        ))
        .unwrap();
        let pipes = catalog.find("pipe-tables").unwrap();
        assert_eq!(pipes.standing(None), Standing::New);
        assert_eq!(pipes.standing(Some("1.0.0")), Standing::Update);
        assert_eq!(pipes.standing(Some("1.1.0")), Standing::Installed);
        assert_eq!(pipes.standing(Some("2.0.0")), Standing::Newer);
        let rates = catalog.find("rates").unwrap();
        assert_eq!(rates.sha256, SHA);
        assert_eq!(rates.standing(None), Standing::Incompatible);
        assert_eq!(catalog.categories(), ["Finance", "Formats"]);
        assert!(pipes.matches("MARK") && pipes.matches("") && !pipes.matches("rates"));
        assert!(pipes.verify(b"abc").is_ok());
        assert!(pipes.verify(b"abd").unwrap_err().message.contains(SHA));
    }

    #[test]
    fn problems_point_at_the_listing_and_its_line() {
        let wrong =
            |from: &str, to: &str| Catalog::parse(&index("").replace(from, to)).unwrap_err();
        let problem = wrong(SHA, "123");
        assert_eq!(
            (problem.file.as_str(), problem.line, problem.field.as_str()),
            (INDEX, Some(13), "plugins[0].sha256")
        );
        assert_eq!(wrong(".seraplugin", ".zip").field, "plugins[0].download");
        assert_eq!(
            wrong("https://example", "http://example").field,
            "plugins[0].download"
        );
        assert_eq!(
            wrong("\"files\"", "\"camera\"").field,
            "plugins[0].capabilities[0]"
        );
        assert_eq!(wrong("1.1.0\"", "soon\"").field, "plugins[0].version");
        assert_eq!(wrong("\"format\": 1", "\"format\": 9").field, "format");
        assert_eq!(
            wrong("https://example.com/", "../").field,
            "plugins[0].download"
        );
        assert!(Catalog::parse(&index("").replace("https://example.com/", "archives/")).is_ok());
        let twice = Catalog::parse(&index(&format!(
            r#", {{ "id": "pipe-tables", "name": "Again", "version": "1.0.0", "download": "https://e.com/a.seraplugin", "sha256": "{SHA}" }}"#
        )))
        .unwrap_err();
        assert_eq!(twice.field, "plugins[1].id");
    }

    #[test]
    fn relative_addresses_sit_next_to_the_index() {
        assert_eq!(
            resolve(
                "https://raw.example.com/plugins/main/index.json",
                "archives/a.seraplugin"
            ),
            "https://raw.example.com/plugins/main/archives/a.seraplugin"
        );
        assert_eq!(
            resolve(
                "https://raw.example.com/index.json",
                "https://cdn.example.com/a.seraplugin"
            ),
            "https://cdn.example.com/a.seraplugin"
        );
        assert_eq!(
            Path::new(&resolve("C:/mirror/index.json", "archives/a.seraplugin")),
            Path::new("C:/mirror").join("archives/a.seraplugin")
        );
    }

    #[test]
    fn the_archive_must_hold_what_the_catalog_lists() {
        let catalog = Catalog::parse(&index("")).unwrap();
        let listing = catalog.find("pipe-tables").unwrap();
        let manifest = |json: &str| Manifest::parse(json).unwrap();
        assert!(listing
            .agrees(&manifest(r#"{ "id": "pipe-tables", "name": "P", "version": "1.1.0", "capabilities": ["files"] }"#))
            .is_ok());
        let sneaky = listing
            .agrees(&manifest(r#"{ "id": "pipe-tables", "name": "P", "version": "1.1.0", "capabilities": ["files", "network"] }"#))
            .unwrap_err();
        assert_eq!(sneaky.field, "pipe-tables.capabilities");
        assert!(listing
            .agrees(&manifest(
                r#"{ "id": "pipe-tables", "name": "P", "version": "1.0.0" }"#
            ))
            .is_err());
    }

    #[test]
    fn the_documented_catalog_holds_the_archives_it_lists() {
        let index =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/plugins/catalog/index.json");
        let catalog = Catalog::parse(&std::fs::read_to_string(&index).unwrap()).unwrap();
        assert!(!catalog.listings.is_empty());
        catalog.listings.iter().for_each(|listing| {
            let address = resolve(&index.to_string_lossy(), &listing.download);
            let bytes = std::fs::read(&address).unwrap();
            listing.verify(&bytes).unwrap();
            let scratch = std::env::temp_dir().join(format!(
                "sera-catalog-doc-{}-{}",
                listing.id,
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&scratch);
            let root = archive::unpack(&bytes, &scratch).unwrap();
            let plugin = super::super::Plugin::load(&root).unwrap();
            listing.agrees(&plugin.manifest).unwrap();
        });
    }
}
