import { h, icon } from "../core/dom.js";
import { ago, count } from "../core/format.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { actions } from "../commands/actions.js";
import { recent } from "../commands/recent.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

class Start {
    constructor(glyph, title, run, keys) {
        this.glyph = glyph;
        this.title = title;
        this.run = run;
        this.keys = keys;
    }

    render() {
        return h(
            "button.action",
            { type: "button", onclick: () => this.run() },
            icon(this.glyph),
            h("span", {}, this.title),
            h("kbd", {}, this.keys()),
        );
    }
}

const STARTS = [
    new Start(
        "folder",
        "Open file…",
        () => actions.open(),
        () => commands.keys("file.open"),
    ),
    new Start(
        "link",
        "Open from URL…",
        () => actions.openUrl(),
        () => commands.keys("file.open-url"),
    ),
    new Start(
        "grid",
        "Connect to a database…",
        () => commands.run("file.connect"),
        () => commands.keys("file.connect"),
    ),
    new Start(
        "table",
        "Paste a table",
        () => commands.run("data.paste"),
        () => commands.shown("Mod+V"),
    ),
    new Start(
        "code",
        "New notebook…",
        () => commands.run("file.notebook"),
        () => commands.keys("file.notebook"),
    ),
    new Start(
        "search",
        "All commands",
        () => commands.run("view.palette"),
        () => commands.keys("view.palette"),
    ),
];

function reopen(entry) {
    actions.openPath(entry.path).catch((error) => {
        toasts.error(error);
        recent.forget(entry.path);
    });
}

function file(entry) {
    return h(
        "li",
        {},
        h(
            "button.recent-open",
            { type: "button", title: entry.path, onclick: () => reopen(entry) },
            h("span.recent-name", {}, entry.name),
            h("span.recent-folder", {}, entry.folder),
            h("span.recent-meta", {}, entry.rows ? `${count(entry.rows)} × ${entry.columns}` : ""),
            h("span.recent-meta", {}, ago(entry.at)),
        ),
        h(
            "button.recent-forget",
            {
                type: "button",
                title: "Remove from recent files",
                "aria-label": `Remove ${entry.name} from recent files`,
                onclick: () => recent.forget(entry.path),
            },
            icon("x"),
        ),
    );
}

export class Welcome extends View {
    constructor(root) {
        super(root, ["samples", "info", "recent", "keymap"]);
    }

    recent() {
        const files = recent.list();
        return files.length
            ? h("ul.recent-list", {}, files.map(file))
            : h("p.welcome-empty", {}, "Files you open will be listed here, one click away.");
    }

    samples() {
        return h(
            "ul.sample-list",
            {},
            (store.samples ?? []).map((sample) =>
                h(
                    "li",
                    {},
                    h(
                        "button",
                        { type: "button", onclick: () => actions.sample(sample.id) },
                        icon("chart"),
                        h("strong", {}, sample.title),
                        h("span", {}, sample.summary),
                        icon("arrow-right"),
                    ),
                ),
            ),
        );
    }

    render() {
        const extensions = store.info?.extensions ?? [];
        this.fill(
            h(
                "div.welcome",
                {},
                h(
                    "header.welcome-head",
                    {},
                    h("img", { src: "assets/icon.png", alt: "" }),
                    h(
                        "div",
                        {},
                        h("h1", {}, "Sera Desktop"),
                        h("p.lede", {}, "Open a dataset, shape it, chart it with SeraPlot and export it."),
                    ),
                ),
                h(
                    "div.welcome-grid",
                    {},
                    h(
                        "section",
                        {},
                        h("h2.section-title", {}, "Start"),
                        h(
                            "div.start",
                            {},
                            STARTS.map((start) => start.render()),
                        ),
                    ),
                    h("section", {}, h("h2.section-title", {}, "Recent"), this.recent()),
                ),
                h("section", {}, h("h2.section-title", {}, "Try a sample"), this.samples()),
                h(
                    "p.hint",
                    {},
                    h("span", {}, "Drop files anywhere on the window. Reads"),
                    extensions.map((e) => h("code", {}, `.${e}`)),
                ),
            ),
        );
    }
}
