use super::{data, escape, fill, Content, File, Kind, Options, Slot, Snippet, Target};

const STYLE: &str = include_str!("templates/style.css");
const DOCUMENT: &str = include_str!("templates/document.html");
const FIGURE: &str = include_str!("templates/figure.html");
const CHART: &str = include_str!("templates/chart.html");
const EMBED: &str = include_str!("templates/embed.html");
const SNIPPET: &str = include_str!("templates/snippet.html");
const BLOCK: &str = include_str!("templates/block.html");
const REFRESH: &str = include_str!("templates/refresh.js");
const HOOK: &str = include_str!("templates/hook.html");
const OPEN: &str = include_str!("templates/open.html");

const INDEX: &str = "index.html";
const UNTITLED: &str = "Charts";

fn heading(options: &Options) -> String {
    match options.name.trim() {
        "" => UNTITLED.to_owned(),
        name => name.to_owned(),
    }
}

fn count(slots: &[Slot]) -> String {
    match slots.len() {
        1 => "1 chart".to_owned(),
        n => format!("{n} charts"),
    }
}

fn figure(slot: &Slot, frame: &str, link: Option<&str>) -> String {
    let ratio = format!("{} / {}", slot.piece.width.max(1), slot.piece.height.max(1));
    let open = link.map_or_else(String::new, |link| fill(OPEN, &[("link", link)]));

    fill(
        FIGURE,
        &[
            ("title", &escape(&slot.piece.title)),
            ("frame", frame),
            ("ratio", &ratio),
            ("open", open.trim_end()),
        ],
    )
}

fn document(options: &Options, slots: &[Slot], style: &str, figures: String) -> String {
    fill(
        DOCUMENT,
        &[
            ("title", &escape(&heading(options))),
            ("count", &count(slots)),
            ("style", style),
            ("figures", &figures),
        ],
    )
}

pub trait Layout: Sync {
    fn files(&self, slots: &[Slot], options: &Options) -> Vec<File>;

    fn page(&self, slot: &Slot) -> String;

    fn image(&self, slot: &Slot) -> Option<String>;

    fn marks(&self) -> &'static [&'static str] {
        &[]
    }

    fn target(&self, slot: &Slot, _: &Options) -> Target {
        Target {
            slug: slot.slug.clone(),
            title: slot.piece.title.clone(),
            page: self.page(slot),
            image: self.image(slot),
            width: slot.piece.width,
            height: slot.piece.height,
        }
    }
}

pub struct Single;

impl Layout for Single {
    fn files(&self, slots: &[Slot], options: &Options) -> Vec<File> {
        let frame = |slot: &Slot| format!("srcdoc=\"{}\"", escape(&slot.piece.html));
        let figures: String = slots
            .iter()
            .map(|slot| figure(slot, &frame(slot), None))
            .collect();
        let style = format!("<style>\n{STYLE}</style>");

        vec![File::text(
            INDEX,
            Kind::Page,
            document(options, slots, &style, figures),
        )]
    }

    fn page(&self, _: &Slot) -> String {
        INDEX.to_owned()
    }

    fn image(&self, _: &Slot) -> Option<String> {
        None
    }
}

pub struct Site;

impl Site {
    fn chart(&self, slot: &Slot, options: &Options) -> String {
        let hook = options.source().map_or_else(String::new, |source| {
            let hook = fill(HOOK, &[("slug", &slot.slug), ("source", &escape(source))]);

            hook.trim_end().to_owned()
        });

        fill(
            CHART,
            &[
                ("title", &escape(&slot.piece.title)),
                ("html", &escape(&slot.piece.html)),
                ("hook", &hook),
            ],
        )
    }

    fn snippet(&self, snippet: &Snippet, target: &Target) -> String {
        let text = escape(&snippet.render(target));

        fill(SNIPPET, &[("title", snippet.title()), ("text", &text)])
    }

    fn block(&self, slot: &Slot, options: &Options) -> String {
        let target = self.target(slot, options);
        let snippets: String = Snippet::all()
            .into_iter()
            .map(|snippet| self.snippet(snippet, &target))
            .collect();

        fill(
            BLOCK,
            &[("title", &escape(&target.title)), ("snippets", &snippets)],
        )
    }

    fn embed(&self, slots: &[Slot], options: &Options) -> String {
        let blocks: String = slots.iter().map(|slot| self.block(slot, options)).collect();
        let title = escape(&heading(options));

        fill(EMBED, &[("title", &title), ("blocks", &blocks)])
    }

    fn engine(&self, options: &Options) -> Vec<File> {
        let sized = |path: &str, part: &'static str, size: u64| File {
            path: path.to_owned(),
            kind: Kind::Engine,
            content: Content::Engine(part, size),
        };

        vec![
            sized("engine/seraplot-web.js", "script", options.engine.script),
            sized("engine/seraplot_bg.wasm", "binary", options.engine.binary),
            File::text("refresh.js", Kind::Engine, REFRESH.to_owned()),
        ]
    }
}

impl Layout for Site {
    fn files(&self, slots: &[Slot], options: &Options) -> Vec<File> {
        let frame = |slot: &Slot| format!("src=\"charts/{}.html\"", slot.slug);
        let link = |slot: &Slot| format!("charts/{}.html", slot.slug);
        let figures: String = slots
            .iter()
            .map(|slot| figure(slot, &frame(slot), Some(&link(slot))))
            .collect();
        let style = "<link rel=\"stylesheet\" href=\"style.css\">";

        let mut files = vec![
            File::text(INDEX, Kind::Page, document(options, slots, style, figures)),
            File::text("style.css", Kind::Page, STYLE.to_owned()),
            File::text("embed.html", Kind::Page, self.embed(slots, options)),
            File::text("data.json", Kind::Data, data(slots)),
        ];

        for slot in slots {
            let page = self.page(slot);
            let image = format!("charts/{}.svg", slot.slug);

            files.push(File::text(page, Kind::Page, self.chart(slot, options)));
            files.push(File::text(image, Kind::Image, slot.piece.svg.clone()));
        }

        if options.source().is_some() {
            files.extend(self.engine(options));
        }

        files
    }

    fn page(&self, slot: &Slot) -> String {
        format!("charts/{}.html", slot.slug)
    }

    fn image(&self, slot: &Slot) -> Option<String> {
        Some(format!("charts/{}.svg", slot.slug))
    }

    fn marks(&self) -> &'static [&'static str] {
        &[INDEX, "embed.html"]
    }
}
