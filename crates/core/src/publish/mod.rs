mod formats;
mod layouts;
mod snippets;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

pub use layouts::{Layout, Single, Site};

const FALLBACK: &str = "chart";
const MARK: &str = "<meta name=\"generator\" content=\"Sera Desktop\" />";
const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];
const PORTS: [&str; 2] = ["com", "lpt"];
const OPEN: &str = "{{";
const CLOSE: &str = "}}";
const MARKDOWN: [char; 3] = ['\\', '[', ']'];

pub struct Format(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub u64,
    pub &'static dyn Layout,
);

inventory::collect!(Format);

impl Format {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn budget(&self) -> u64 {
        self.3
    }

    pub fn layout(&self) -> &'static dyn Layout {
        self.4
    }

    pub fn all() -> Vec<&'static Format> {
        let mut all: Vec<_> = inventory::iter::<Format>.into_iter().collect();

        all.sort_by_key(|format| format.2);

        all
    }

    pub fn find(id: &str) -> Option<&'static Format> {
        inventory::iter::<Format>
            .into_iter()
            .find(|format| format.id() == id)
    }
}

pub struct Snippet(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub &'static str,
    pub &'static str,
);

inventory::collect!(Snippet);

impl Snippet {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn all() -> Vec<&'static Snippet> {
        let mut all: Vec<_> = inventory::iter::<Snippet>.into_iter().collect();

        all.sort_by_key(|snippet| snippet.2);

        all
    }

    pub fn render(&self, target: &Target) -> String {
        let template = match target.image {
            Some(_) => self.3,
            None => self.4,
        };
        let (width, height) = (target.width.to_string(), target.height.to_string());
        let image = target.image.clone().unwrap_or_default();

        fill(
            template,
            &[
                ("page", &target.page),
                ("image", &image),
                ("title", &escape(&target.title)),
                ("label", &label(&target.title)),
                ("width", &width),
                ("height", &height),
            ],
        )
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Piece {
    pub title: String,
    pub html: String,
    pub svg: String,
    pub recipe: Value,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Engine {
    pub script: u64,
    pub binary: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Options {
    pub name: String,
    pub refresh: Option<String>,
    pub engine: Engine,
}

impl Options {
    pub fn source(&self) -> Option<&str> {
        self.refresh
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Page,
    Image,
    Data,
    Engine,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Content {
    Text(String),
    Engine(&'static str, u64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub kind: Kind,
    pub content: Content,
}

impl File {
    pub fn text(path: impl Into<String>, kind: Kind, text: String) -> Self {
        Self {
            path: path.into(),
            kind,
            content: Content::Text(text),
        }
    }

    pub fn bytes(&self) -> u64 {
        match &self.content {
            Content::Text(text) => text.len() as u64,
            Content::Engine(_, size) => *size,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot<'a> {
    pub slug: String,
    pub piece: &'a Piece,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Target {
    pub slug: String,
    pub title: String,
    pub page: String,
    pub image: Option<String>,
    pub width: u32,
    pub height: u32,
}

pub struct Plan {
    pub format: &'static Format,
    pub files: Vec<File>,
    pub targets: Vec<Target>,
}

impl Plan {
    pub fn of(format: &'static Format, pieces: &[Piece], options: &Options) -> Self {
        let slots = slots(pieces);
        let layout = format.layout();

        Self {
            files: layout.files(&slots, options),
            targets: slots
                .iter()
                .map(|slot| layout.target(slot, options))
                .collect(),
            format,
        }
    }

    pub fn total(&self) -> u64 {
        self.files.iter().map(File::bytes).sum()
    }

    pub fn over(&self) -> bool {
        self.total() > self.format.budget()
    }

    pub fn parts(&self) -> BTreeMap<Kind, u64> {
        let mut parts = BTreeMap::new();

        for file in &self.files {
            *parts.entry(file.kind).or_insert(0) += file.bytes();
        }

        parts
    }

    pub fn snippets(&self) -> Vec<Value> {
        let render = |target: &Target| {
            let snippets: Vec<Value> = Snippet::all()
                .into_iter()
                .map(|s| json!({ "id": s.id(), "title": s.title(), "text": s.render(target) }))
                .collect();

            json!({ "slug": target.slug, "title": target.title, "snippets": snippets })
        };

        self.targets.iter().map(render).collect()
    }
}

pub fn marked(html: &str) -> bool {
    html.split_once("</head>")
        .is_some_and(|(head, _)| head.contains(MARK))
}

fn reserved(name: &str) -> bool {
    let port = |prefix: &str| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.len() == 1 && rest.chars().all(|c| c.is_ascii_digit()))
    };

    RESERVED.contains(&name) || PORTS.into_iter().any(port)
}

pub fn slug(title: &str) -> String {
    let mut out = String::new();

    for c in title.to_lowercase().chars() {
        match c.is_ascii_alphanumeric() {
            true => out.push(c),
            false if !out.ends_with('-') && !out.is_empty() => out.push('-'),
            false => {}
        }
    }

    match out.trim_matches('-') {
        "" => FALLBACK.to_owned(),
        device if reserved(device) => format!("{FALLBACK}-{device}"),
        trimmed => trimmed.to_owned(),
    }
}

pub fn slots(pieces: &[Piece]) -> Vec<Slot<'_>> {
    let mut taken = BTreeSet::new();

    pieces
        .iter()
        .map(|piece| {
            let base = slug(&piece.title);
            let free = (1..)
                .map(|n| match n {
                    1 => base.clone(),
                    n => format!("{base}-{n}"),
                })
                .find(|candidate| !taken.contains(candidate))
                .unwrap_or_default();

            taken.insert(free.clone());

            Slot { slug: free, piece }
        })
        .collect()
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }

    out
}

pub fn label(text: &str) -> String {
    let mut out = String::with_capacity(text.len());

    for c in text.chars() {
        if MARKDOWN.contains(&c) {
            out.push('\\');
        }

        out.push(c);
    }

    out
}

pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;

    while let Some((before, after)) = rest.split_once(OPEN) {
        let slot = after.split_once(CLOSE).and_then(|(key, tail)| {
            let found = values.iter().find(|(name, _)| *name == key)?;

            Some((found.1, tail))
        });

        out.push_str(before);

        rest = match slot {
            Some((value, tail)) => {
                out.push_str(value);
                tail
            }
            None => {
                out.push_str(OPEN);
                after
            }
        };
    }

    out.push_str(rest);
    out
}

pub fn data(slots: &[Slot]) -> String {
    let charts: Map<String, Value> = slots
        .iter()
        .map(|slot| {
            let mut recipe = slot.piece.recipe.clone();

            recipe["title"] = json!(slot.piece.title);

            (slot.slug.clone(), recipe)
        })
        .collect();
    let document = json!({ "generator": "Sera Desktop", "charts": charts });

    serde_json::to_string_pretty(&document).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(title: &str) -> Piece {
        Piece {
            title: title.into(),
            html: "<html><body><svg data-idx=\"0\"></svg><script>x()</script></body></html>".into(),
            svg: "<svg></svg>".into(),
            recipe: json!({ "family": "bar", "kwargs": { "values": [1, 2] }, "methods": [] }),
            width: 640,
            height: 400,
        }
    }

    fn site(refresh: Option<&str>) -> Plan {
        let pieces = [piece("Revenue by region"), piece("Revenue by region")];
        let options = Options {
            name: "Q3 review".into(),
            refresh: refresh.map(str::to_owned),
            engine: Engine {
                script: 200,
                binary: 16_000,
            },
        };

        Plan::of(Format::find("site").unwrap(), &pieces, &options)
    }

    fn paths(plan: &Plan) -> Vec<&str> {
        plan.files.iter().map(|f| f.path.as_str()).collect()
    }

    #[test]
    fn formats_and_snippets_are_registered_once() {
        let formats = Format::all();
        let snippets = Snippet::all();

        assert_eq!(
            formats.iter().map(|f| f.id()).collect::<Vec<_>>(),
            ["file", "site"]
        );
        assert_eq!(
            snippets.iter().map(|s| s.id()).collect::<Vec<_>>(),
            ["html", "markdown", "notebook"]
        );
        assert!(formats.iter().all(|f| f.budget() > 0));
    }

    #[test]
    fn slugs_are_readable_and_unique() {
        assert_eq!(slug("Revenue by region (€)"), "revenue-by-region");
        assert_eq!(slug("  ¿¡  "), "chart");

        let pieces = [piece("A b"), piece("a-b"), piece("A b")];
        let slugs: Vec<String> = slots(&pieces).into_iter().map(|s| s.slug).collect();

        assert_eq!(slugs, ["a-b", "a-b-2", "a-b-3"]);
    }

    #[test]
    fn slugs_avoid_the_names_windows_reserves() {
        for name in ["CON", "prn", "Aux", "nul", "com1", "LPT9", " con! "] {
            assert!(slug(name).starts_with("chart-"), "{name}");
        }

        assert_eq!(slug("con"), "chart-con");
        assert_eq!(slug("Contract"), "contract");
        assert_eq!(slug("com10"), "com10");
        assert_eq!(slug("Con 1"), "con-1");

        let pieces = [piece("con"), piece("chart con"), piece("CON")];
        let slugs: Vec<String> = slots(&pieces).into_iter().map(|s| s.slug).collect();

        assert_eq!(slugs, ["chart-con", "chart-con-2", "chart-con-3"]);
    }

    #[test]
    fn only_the_pages_of_a_published_site_carry_its_marks() {
        let plan = site(None);
        let marks = plan.format.layout().marks();

        assert_eq!(marks, ["index.html", "embed.html"]);

        for file in plan
            .files
            .iter()
            .filter(|f| marks.contains(&f.path.as_str()))
        {
            let Content::Text(html) = &file.content else {
                panic!("the page is text");
            };

            assert!(marked(html), "{}", file.path);
        }

        let quoted = format!("<html><head></head><body>{MARK}</body></html>");

        assert!(!marked(&quoted));
        assert!(!marked("<html><head><title>Mine</title></head></html>"));
        assert!(Format::find("file").unwrap().layout().marks().is_empty());
    }

    #[test]
    fn one_file_holds_every_chart_in_its_own_frame() {
        let pieces = [piece("Revenue"), piece("Units <sold>")];
        let plan = Plan::of(Format::find("file").unwrap(), &pieces, &Options::default());

        assert_eq!(paths(&plan), ["index.html"]);

        let Content::Text(html) = &plan.files[0].content else {
            panic!("the page is text");
        };

        assert_eq!(html.matches("<iframe").count(), 2);
        assert!(html.contains("srcdoc=\"&lt;html&gt;"));
        assert!(html.contains("Units &lt;sold&gt;"));
        assert!(!html.contains("<script>x()"));
        assert!(!plan.over());
    }

    #[test]
    fn a_site_has_pages_images_data_and_an_embed_page() {
        let plan = site(None);

        assert_eq!(
            paths(&plan),
            [
                "index.html",
                "style.css",
                "embed.html",
                "data.json",
                "charts/revenue-by-region.html",
                "charts/revenue-by-region.svg",
                "charts/revenue-by-region-2.html",
                "charts/revenue-by-region-2.svg",
            ]
        );

        let parts = plan.parts();

        assert!(parts[&Kind::Page] > 0 && parts[&Kind::Image] > 0 && parts[&Kind::Data] > 0);
        assert!(!parts.contains_key(&Kind::Engine));
    }

    #[test]
    fn refreshing_adds_the_engine_and_points_pages_at_the_source() {
        let plan = site(Some(" https://example.org/q3/data.json "));
        let total: u64 = plan.files.iter().map(File::bytes).sum();

        assert!(paths(&plan).contains(&"refresh.js"));
        assert!(plan.parts()[&Kind::Engine] > 16_200);
        assert_eq!(plan.total(), total);

        let page = plan
            .files
            .iter()
            .find(|f| f.path == "charts/revenue-by-region.html")
            .unwrap();
        let Content::Text(html) = &page.content else {
            panic!("the page is text");
        };

        assert!(html.contains("data-source=\"https://example.org/q3/data.json\""));
    }

    #[test]
    fn snippets_point_at_the_page_and_the_image() {
        let plan = site(None);
        let snippets = plan.snippets();
        let texts: Vec<&str> = snippets[0]["snippets"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["text"].as_str())
            .collect();

        assert!(texts[0].starts_with("<iframe src=\"charts/revenue-by-region.html\""));
        assert!(texts[1].contains("(charts/revenue-by-region.svg)"));
        assert!(texts[2].contains("IFrame(\"charts/revenue-by-region.html\", width=640"));

        let file = Plan::of(
            Format::find("file").unwrap(),
            &[piece("A")],
            &Options::default(),
        );
        let markdown = file.snippets()[0]["snippets"][1]["text"].clone();

        assert_eq!(markdown, json!("[A](index.html)"));
    }

    #[test]
    fn titles_stay_whole_in_pages_and_snippets() {
        let title = "Net \"margin\" [EUR] {{open}} {{frame}}";
        let pieces = [piece(title)];
        let plan = Plan::of(Format::find("site").unwrap(), &pieces, &Options::default());
        let snippets = plan.snippets();
        let text = |at: usize| snippets[0]["snippets"][at]["text"].as_str().unwrap();

        assert!(text(0).contains("title=\"Net &quot;margin&quot; [EUR] {{open}} {{frame}}\""));
        assert!(text(1).starts_with("[![Net \"margin\" \\[EUR\\] {{open}} {{frame}}]("));

        let Content::Text(index) = &plan.files[0].content else {
            panic!("the page is text");
        };

        assert!(index.contains("<span>Net &quot;margin&quot; [EUR] {{open}} {{frame}}</span>"));
        assert_eq!(index.matches("<iframe").count(), 1);
    }

    #[test]
    fn data_lists_every_chart_recipe_by_slug() {
        let pieces = [piece("A")];
        let document: Value = serde_json::from_str(&data(&slots(&pieces))).unwrap();

        assert_eq!(document["charts"]["a"]["family"], json!("bar"));
        assert_eq!(document["charts"]["a"]["title"], json!("A"));
    }
}
