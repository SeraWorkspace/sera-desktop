import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { plugins } from "../commands/plugins.js";
import { settingField } from "./controls.js";
import { toasts } from "./toast.js";

const KINDS = [
    ["sources", "Opens", (items) => items.map((e) => `.${e}`).join(", ")],
    ["exporters", "Saves", (items) => items.map((e) => `.${e}`).join(", ")],
    ["transforms", "Script verbs", (items) => items.map((t) => t.name).join(", ")],
    ["commands", "Commands", (items) => items.map((c) => c.title).join(", ")],
];

const META = [
    ["author", (value) => value],
    ["license", (value) => value],
    ["api", (value) => `API ${value}`],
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
        this.render();
        this.root.hidden = false;
        this.dialog.querySelector("button.primary").focus();
    }

    render() {
        const { folder = "", plugins: installed = [], failures = [] } = store.plugins ?? {};
        this.intro.replaceChildren(
            "A plugin is a folder in ",
            h("code", {}, folder),
            " holding a plugin.json and a main.rhai. It can open new file formats, save new ones, add script verbs and commands. Restart Sera Desktop after adding one.",
        );
        this.list.replaceChildren(
            ...installed.map((plugin) => this.row(plugin)),
            ...failures.map((failure) => this.failure(failure)),
            ...(installed.length || failures.length ? [] : [h("li.plugins-empty", {}, "No plugins installed yet.")]),
        );
    }

    close() {
        this.root.hidden = true;
    }

    row(plugin) {
        const meta = META.filter(([key]) => plugin[key]).map(([key, shown]) => shown(plugin[key]));
        return h(
            "li.plugin",
            {},
            h(
                "div.plugin-head",
                {},
                plugin.icon && h("img.plugin-icon", { src: plugin.icon, alt: "" }),
                h("strong", {}, plugin.name),
                h("span.plugin-version", {}, plugin.version),
                meta.length > 0 && h("span.plugin-meta", {}, meta.join(" · ")),
            ),
            plugin.description && h("p.plugin-text", {}, plugin.description),
            ...KINDS.filter(([kind]) => plugin[kind].length).map(([kind, label, shown]) =>
                h("div.plugin-kind", {}, h("span", {}, label), h("span", {}, shown(plugin[kind]))),
            ),
            plugin.requires.length > 0 &&
                h(
                    "div.plugin-kind",
                    {},
                    h("span", {}, "Needs"),
                    h("span", {}, plugin.requires.map((r) => `${r.id} ${r.range}`).join(", ")),
                ),
            plugin.homepage &&
                h(
                    "div.plugin-kind",
                    {},
                    h("span", {}, "Homepage"),
                    h("a", { href: plugin.homepage, target: "_blank", rel: "noreferrer" }, plugin.homepage),
                ),
            plugin.capabilities.length > 0 &&
                h(
                    "div.plugin-kind",
                    {},
                    h("span", {}, "Permissions"),
                    h(
                        "span.plugin-grants",
                        { role: "group", "aria-label": `Permissions of ${plugin.name}` },
                        plugin.capabilities.map((c) => this.grant(plugin, c)),
                    ),
                ),
            plugin.settings.length > 0 && this.settings(plugin),
        );
    }

    grant(plugin, capability) {
        const toggle = () =>
            plugins.grant(plugin.id, capability.id, !capability.granted).then(
                () => (
                    this.render(),
                    toasts.show(
                        `${capability.granted ? "Took back" : "Granted"} ${capability.title} for ${plugin.name}`,
                    )
                ),
                (error) => toasts.error(error),
            );
        return h(
            "button.plugin-grant",
            {
                type: "button",
                title: capability.description,
                "aria-pressed": String(capability.granted),
                onclick: toggle,
            },
            capability.title,
        );
    }

    settings(plugin) {
        const values = Object.fromEntries(plugin.settings.map((s) => [s.key, s.value ?? s.default]));
        const save = () =>
            plugins.configure(plugin.id, values).then(
                () => (this.render(), toasts.show(`Saved the settings of ${plugin.name}`)),
                (error) => toasts.error(error),
            );
        return h(
            "div.plugin-settings",
            {},
            ...plugin.settings.map((setting) =>
                settingField(setting, values[setting.key], (value) => (values[setting.key] = value)),
            ),
            h("div.plugin-settings-actions", {}, h("button.tool", { type: "button", onclick: save }, "Save settings")),
        );
    }

    failure({ folder, error, problem }) {
        return h(
            "li.plugin.failed",
            {},
            h("div.plugin-head", {}, h("strong", {}, String(folder).split(/[\\/]/).pop())),
            h("p.plugin-text", {}, problem?.text ?? error),
        );
    }
}
