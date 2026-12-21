import { h } from "../core/dom.js";
import { store } from "../core/store.js";

const KINDS = [
    ["sources", "Opens", (items) => items.map((e) => `.${e}`).join(", ")],
    ["exporters", "Saves", (items) => items.map((e) => `.${e}`).join(", ")],
    ["transforms", "Script verbs", (items) => items.map((t) => t.name).join(", ")],
    ["commands", "Commands", (items) => items.map((c) => c.title).join(", ")],
];

export class PluginsDialog {
    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.list = h("ul.plugins-list");
        this.dialog = h(
            "div.dialog.plugins",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Plugins",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Plugins"),
            this.intro,
            this.list,
            h(
                "div.dialog-actions",
                {},
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Done"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        const { folder = "", plugins = [], failures = [] } = store.plugins ?? {};
        this.intro.replaceChildren(
            "A plugin is a folder in ",
            h("code", {}, folder),
            " holding a plugin.json and a main.rhai. It can open new file formats, save new ones, add script verbs and commands. Restart Sera Desktop after adding one.",
        );
        this.list.replaceChildren(
            ...plugins.map((plugin) => this.row(plugin)),
            ...failures.map((failure) => this.failure(failure)),
            ...(plugins.length || failures.length ? [] : [h("li.plugins-empty", {}, "No plugins installed yet.")]),
        );
        this.root.hidden = false;
        this.dialog.querySelector("button.primary").focus();
    }

    close() {
        this.root.hidden = true;
    }

    row(plugin) {
        return h(
            "li.plugin",
            {},
            h("div.plugin-head", {}, h("strong", {}, plugin.name), h("span.plugin-version", {}, plugin.version)),
            plugin.description && h("p.plugin-text", {}, plugin.description),
            ...KINDS.filter(([kind]) => plugin[kind].length).map(([kind, label, shown]) =>
                h("div.plugin-kind", {}, h("span", {}, label), h("span", {}, shown(plugin[kind]))),
            ),
        );
    }

    failure({ folder, error }) {
        return h(
            "li.plugin.failed",
            {},
            h("div.plugin-head", {}, h("strong", {}, String(folder).split(/[\\/]/).pop())),
            h("p.plugin-text", {}, error),
        );
    }
}
