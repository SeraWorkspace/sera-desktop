import { dialog } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { plugins } from "../commands/plugins.js";
import { PluginCatalog, badge, monogram } from "./catalog.js";
import { settingField } from "./controls.js";
import { toasts } from "./toast.js";

const ARMED = 4000;
const FOLLOW = 1500;
const IDLE = 10000;
const ARCHIVES = [{ name: "Sera Desktop plugin", extensions: ["seraplugin", "zip"] }];

const ADDS = [
    ["sources", "Opens", (items) => items.map((e) => `.${e}`).join(", ")],
    ["exporters", "Saves", (items) => items.map((e) => `.${e}`).join(", ")],
    ["transforms", "Script verbs", (items) => items.map((t) => t.signature || t.name).join(", ")],
    ["commands", "Commands", (items) => items.map((c) => c.title).join(", ")],
];

const META = [
    ["author", (value) => value],
    ["license", (value) => value],
    ["api", (value) => `API ${value}`],
];

const STATES = [
    ["safe", "Off, safe mode", (plugin, listed) => !plugin.loaded && listed.safe],
    ["off", "Off", (plugin) => !plugin.loaded],
    ["errors", "Errors", (plugin) => plugin.errors.length > 0],
    ["on", "On", () => true],
];

const ORIGINS = {
    folder: "a folder",
    archive: "an archive",
    download: "a web archive",
    git: "a git repository",
    catalog: "the community catalog",
};

const TABS = [
    ["installed", "Installed"],
    ["browse", "Browse"],
];

const time = (at) => new Date(at).toLocaleTimeString();
const folderName = (folder) => String(folder).split(/[\\/]/).pop();
const stateOf = (plugin, listed) => STATES.find(([, , test]) => test(plugin, listed));

class Section {
    constructor(id, title, shows, draw) {
        this.id = id;
        this.title = title;
        this.shows = shows;
        this.draw = draw;
    }

    render(view, plugin) {
        return h(
            "section.plugin-section",
            { "aria-label": this.title, dataset: { section: this.id } },
            h("h3.plugin-section-title", {}, this.title),
            this.draw(view, plugin),
        );
    }
}

const SECTIONS = [
    new Section(
        "adds",
        "Adds",
        (plugin) => ADDS.some(([kind]) => plugin[kind].length > 0),
        (view, plugin) =>
            h(
                "dl.plugin-facts",
                {},
                ADDS.filter(([kind]) => plugin[kind].length).flatMap(([kind, label, shown]) => [
                    h("dt", {}, label),
                    h("dd", {}, shown(plugin[kind])),
                ]),
            ),
    ),
    new Section(
        "extends",
        "Extends",
        (plugin) => Object.values(plugin.contributes ?? {}).some((items) => items.length > 0),
        (view, plugin) =>
            h(
                "dl.plugin-facts",
                {},
                Object.entries(plugin.contributes).flatMap(([id, items]) => [
                    h("dt", { title: view.point(id)?.description ?? "" }, view.point(id)?.title ?? id),
                    h("dd", {}, items.map((item) => item.title ?? item.name).join(", ")),
                ]),
            ),
    ),
    new Section(
        "permissions",
        "Permissions",
        (plugin) => plugin.capabilities.length > 0,
        (view, plugin) => view.permissions(plugin),
    ),
    new Section(
        "settings",
        "Settings",
        (plugin) => plugin.settings.length > 0,
        (view, plugin) => view.settings(plugin),
    ),
    new Section(
        "errors",
        "Error console",
        () => true,
        (view, plugin) => view.console(plugin),
    ),
    new Section(
        "about",
        "About",
        () => true,
        (view, plugin) =>
            h(
                "dl.plugin-facts",
                {},
                plugin.requires.length > 0 && [
                    h("dt", {}, "Needs"),
                    h("dd", {}, plugin.requires.map((r) => `${r.id} ${r.range}`).join(", ")),
                ],
                h("dt", {}, "Code"),
                h("dd", {}, h("code", {}, plugin.code)),
                plugin.environment.packages.length > 0 && [
                    h("dt", {}, "Python packages"),
                    h("dd", {}, `${plugin.environment.packages.join(", ")} with ${plugin.environment.frame}`),
                ],
                plugin.category && [h("dt", {}, "Category"), h("dd", {}, plugin.category)],
                plugin.keywords.length > 0 && [h("dt", {}, "Keywords"), h("dd", {}, plugin.keywords.join(", "))],
                h("dt", {}, "Installed from"),
                h(
                    "dd",
                    {},
                    plugin.origin
                        ? `${ORIGINS[plugin.origin.kind] ?? plugin.origin.kind}, ${plugin.origin.from}`
                        : "by hand",
                ),
                h("dt", {}, "Folder"),
                h("dd", {}, h("code", {}, String(plugin.folder))),
            ),
    ),
];

export class PluginManager {
    #selected = null;
    #asking = null;
    #armed = null;
    #timer = 0;
    #shown = "";
    #tab = "installed";

    constructor(root) {
        this.root = root;
        this.catalog = new PluginCatalog(this);
        this.tabs = h("div.segmented.plugin-tabs", { role: "tablist", "aria-label": "Plugins view" });
        this.source = h("input.plugin-source", {
            type: "text",
            spellcheck: false,
            placeholder: "Folder, .seraplugin archive or git address",
            "aria-label": "Plugin to install",
            onkeydown: (e) => e.key === "Enter" && this.add(this.source.value),
        });
        this.safeToggle = h("button.plugin-toggle.plugin-safe", {
            type: "button",
            title: "Turn every plugin off until safe mode is switched off",
            onclick: () => this.protect(),
        });
        this.developerToggle = h("button.plugin-toggle.plugin-developer", {
            type: "button",
            title: "Reinstall plugins installed from a folder when their files change, and time every call",
            onclick: () => this.develop(),
        });
        this.list = h("ul.plugin-list", { role: "listbox", "aria-label": "Installed plugins" });
        this.detail = h("div.plugin-detail");
        this.intro = h("p.dialog-text.plugin-intro");
        this.installer = h(
            "div.plugin-install",
            { role: "group", "aria-label": "Install a plugin" },
            this.source,
            h("button.tool", { type: "button", onclick: () => this.pick({ directory: true }) }, "Folder…"),
            h("button.tool", { type: "button", onclick: () => this.pick({ filters: ARCHIVES }) }, "Archive…"),
            h("button.tool.primary", { type: "button", onclick: () => this.add(this.source.value) }, "Install"),
        );
        this.tools = h("div.plugin-tools");
        this.footer = h("div.plugin-footer");
        this.dialog = h(
            "div.dialog.plugins",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Plugins",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h(
                "header.plugin-bar",
                {},
                h("div.plugin-bar-title", {}, h("h2.dialog-title", {}, "Plugins"), this.tabs),
                h(
                    "div.plugin-bar-tools",
                    {},
                    this.developerToggle,
                    this.safeToggle,
                    h("button.tool", { type: "button", onclick: () => this.reload() }, "Reload all"),
                ),
            ),
            this.intro,
            this.tools,
            h("div.plugin-body", {}, this.list, this.detail),
            h(
                "div.dialog-actions",
                {},
                this.footer,
                h("button.tool.plugin-done", { type: "button", onclick: () => this.close() }, "Done"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
        store.on("plugins", () => !this.root.hidden && this.changed() && this.render());
    }

    get listed() {
        return store.plugins ?? { plugins: [], failures: [], folder: "", safe: false };
    }

    point(id) {
        return (this.listed.points ?? []).find((point) => point.id === id);
    }

    get entries() {
        const { plugins: found = [], failures = [] } = this.listed;
        return [
            ...found.map((plugin) => ({ key: plugin.id, plugin })),
            ...failures.map((failure) => ({ key: `broken:${failure.folder}`, failure })),
        ];
    }

    open(tab = "installed") {
        this.#tab = tab;
        this.render();
        this.root.hidden = false;
        (tab === "browse" ? this.catalog.search : this.source).focus();
        if (tab === "browse") this.catalog.open();
        this.follow();
    }

    changed() {
        const key = JSON.stringify(store.plugins);
        const changed = key !== this.#shown;
        this.#shown = key;
        return changed;
    }

    follow() {
        clearTimeout(this.#timer);
        if (this.root.hidden) return;
        plugins.refresh().catch(() => null);
        this.#timer = setTimeout(() => this.follow(), this.listed.developer ? FOLLOW : IDLE);
    }

    close() {
        this.root.hidden = true;
        this.#asking = null;
        clearTimeout(this.#timer);
    }

    show(tab) {
        this.#tab = tab;
        this.render();
        if (tab === "browse") this.catalog.open();
    }

    installed(installed, verb) {
        this.#tab = "installed";
        this.#selected = installed.id;
        this.#asking = installed.plugin.capabilities.some((c) => !c.granted) ? installed.id : null;
        this.render();
        toasts.show(`${verb} ${installed.name} ${installed.plugin.version}`);
    }

    select(key) {
        this.#selected = key;
        this.#armed = null;
        this.render();
    }

    render() {
        const listed = this.listed;
        this.tabs.replaceChildren(
            ...TABS.map(([id, title]) =>
                h(
                    `button${id === this.#tab ? ".on" : ""}`,
                    {
                        type: "button",
                        role: "tab",
                        "aria-selected": String(id === this.#tab),
                        onclick: () => this.show(id),
                    },
                    title,
                ),
            ),
        );
        this.safeToggle.textContent = "Safe mode";
        this.safeToggle.setAttribute("aria-pressed", String(Boolean(listed.safe)));
        this.developerToggle.textContent = "Developer mode";
        this.developerToggle.setAttribute("aria-pressed", String(Boolean(listed.developer)));
        if (this.#tab === "browse") {
            this.intro.replaceChildren(
                "Plugins shared by the community. Each archive is checked against its listed checksum before anything is installed.",
            );
            this.tools.replaceChildren(this.catalog.bar);
            this.footer.replaceChildren(this.catalog.footer());
            return this.catalog.render(this.list, this.detail);
        }
        this.tools.replaceChildren(this.installer);
        this.footer.replaceChildren();
        this.list.setAttribute("aria-label", "Installed plugins");
        const entries = this.entries;
        if (!entries.some((entry) => entry.key === this.#selected)) this.#selected = entries[0]?.key ?? null;
        this.intro.replaceChildren(
            "Plugins live in ",
            h("code", {}, listed.folder ?? ""),
            ". Installing, turning on or off and updating apply at once, without restarting.",
        );
        this.list.replaceChildren(
            ...entries.map((entry) => this.item(entry, listed)),
            ...(entries.length ? [] : [h("li.plugin-none", {}, "No plugins yet")]),
        );
        const current = entries.find((entry) => entry.key === this.#selected);
        this.detail.replaceChildren(
            current?.plugin
                ? this.page(current.plugin, listed)
                : current?.failure
                  ? this.broken(current.failure)
                  : this.empty(),
        );
    }

    item(entry, listed) {
        const [state, label] = entry.plugin ? stateOf(entry.plugin, listed) : ["broken", "Did not load"];
        const name = entry.plugin?.name ?? folderName(entry.failure.folder);
        return h(
            `li.plugin-item.${state}`,
            {
                role: "option",
                tabindex: "0",
                "aria-selected": String(entry.key === this.#selected),
                onclick: () => this.select(entry.key),
                onkeydown: (e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), this.select(entry.key)),
            },
            entry.plugin ? badge(entry.plugin) : monogram(name),
            h("span.plugin-item-name", {}, name),
            h("span.plugin-item-version", {}, entry.plugin?.version ?? ""),
            h("span.plugin-state", { title: label, "aria-label": label }),
        );
    }

    empty() {
        return h(
            "div.plugin-empty",
            {},
            h("strong", {}, "No plugin installed"),
            h(
                "p",
                {},
                "Give a folder holding a plugin.json, a .seraplugin archive or a git address above. A plugin can open and save new file formats, add script verbs and commands.",
            ),
        );
    }

    broken({ folder, problem, error }) {
        return h(
            "div.plugin-page",
            {},
            h(
                "header.plugin-head",
                {},
                monogram(folderName(folder)),
                h("div.plugin-title", {}, h("strong", {}, folderName(folder)), h("span", {}, "Did not load")),
            ),
            h(
                "section.plugin-section",
                { "aria-label": "Problem" },
                h("h3.plugin-section-title", {}, "Problem"),
                h(
                    "ol.plugin-console",
                    {},
                    h(
                        "li.fault",
                        {},
                        h(
                            "span.plugin-where",
                            {},
                            [problem?.file, problem?.line && `line ${problem.line}`, problem?.field]
                                .filter(Boolean)
                                .join(" · "),
                        ),
                        h("span", {}, problem?.message ?? error),
                    ),
                ),
                h("p.plugin-hint", {}, "Fix the file, then Reload all."),
            ),
            h("dl.plugin-facts", {}, h("dt", {}, "Folder"), h("dd", {}, h("code", {}, String(folder)))),
        );
    }

    page(plugin, listed) {
        const meta = META.filter(([key]) => plugin[key]).map(([key, shown]) => shown(plugin[key]));
        return h(
            "div.plugin-page",
            {},
            h(
                "header.plugin-head",
                {},
                badge(plugin),
                h(
                    "div.plugin-title",
                    {},
                    h("strong", {}, plugin.name, h("span.plugin-version", {}, plugin.version)),
                    meta.length > 0 && h("span", {}, meta.join(" · ")),
                ),
                h("div.plugin-actions", {}, ...this.actions(plugin, listed)),
            ),
            plugin.description && h("p.plugin-text", {}, plugin.description),
            this.#asking === plugin.id && this.ask(plugin),
            ...SECTIONS.filter((section) => section.shows(plugin)).map((section) => section.render(this, plugin)),
        );
    }

    actions(plugin, listed) {
        const armed = this.#armed === plugin.id;
        return [
            h(
                "button.plugin-toggle",
                {
                    type: "button",
                    "aria-pressed": String(plugin.enabled),
                    disabled: listed.safe,
                    title: listed.safe ? "Safe mode keeps every plugin off" : null,
                    onclick: () =>
                        this.run(
                            plugins.enable(plugin.id, !plugin.enabled),
                            plugin.enabled ? `Turned ${plugin.name} off` : `Turned ${plugin.name} on`,
                        ),
                },
                plugin.enabled ? "On" : "Off",
            ),
            plugin.origin &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        title: `Install again from ${plugin.origin.from}`,
                        onclick: () => this.run(plugins.update(plugin.id), `Updated ${plugin.name}`),
                    },
                    "Update",
                ),
            /^https?:\/\//.test(plugin.homepage) &&
                h("button.tool", { type: "button", onclick: () => this.run(plugins.browse(plugin.id)) }, "Homepage"),
            h(
                `button.tool.plugin-remove${armed ? ".armed" : ""}`,
                { type: "button", onclick: () => this.remove(plugin) },
                armed ? "Click again to uninstall" : "Uninstall",
            ),
        ];
    }

    ask(plugin) {
        const picked = new Set(plugin.capabilities.map((c) => c.id));
        return h(
            "div.plugin-ask",
            { role: "group", "aria-label": `Permissions asked by ${plugin.name}` },
            h(
                "strong",
                {},
                `${plugin.name} asks for ${plugin.capabilities.length === 1 ? "a permission" : `${plugin.capabilities.length} permissions`}`,
            ),
            h("p", {}, "Nothing is granted until you allow it, and you can take it back here at any time."),
            ...plugin.capabilities.map((capability) =>
                h(
                    "label.flag",
                    {},
                    h("input", {
                        type: "checkbox",
                        checked: true,
                        onchange: (e) => (e.target.checked ? picked.add(capability.id) : picked.delete(capability.id)),
                    }),
                    h(
                        "span",
                        {},
                        capability.title,
                        h("small", {}, capability.description),
                        capability.id === plugin.runs &&
                            plugin.environment.packages.length > 0 &&
                            h("small", {}, `Allowing it installs ${plugin.environment.packages.join(", ")}`),
                    ),
                ),
            ),
            h(
                "div.plugin-ask-actions",
                {},
                h("button.tool", { type: "button", onclick: () => ((this.#asking = null), this.render()) }, "Not now"),
                h(
                    "button.tool.primary",
                    { type: "button", onclick: () => this.allow(plugin, picked) },
                    "Allow selected",
                ),
            ),
        );
    }

    async allow(plugin, picked) {
        this.#asking = null;
        try {
            for (const id of picked) await plugins.grant(plugin.id, id, true);
            toasts.show(`${plugin.name} can now ${picked.size ? "use what you allowed" : "run in its sandbox"}`);
        } catch (error) {
            toasts.error(error);
        }
        this.render();
    }

    permissions(plugin) {
        return h(
            "div.plugin-grants",
            { role: "group", "aria-label": `Permissions of ${plugin.name}` },
            plugin.capabilities.map((capability) =>
                h(
                    "button.plugin-toggle.plugin-grant",
                    {
                        type: "button",
                        title: capability.description,
                        "aria-pressed": String(capability.granted),
                        onclick: () =>
                            this.run(
                                plugins.grant(plugin.id, capability.id, !capability.granted),
                                `${capability.granted ? "Took back" : "Granted"} ${capability.title} for ${plugin.name}`,
                            ),
                    },
                    capability.title,
                ),
            ),
        );
    }

    settings(plugin) {
        const values = Object.fromEntries(plugin.settings.map((s) => [s.key, s.value ?? s.default]));
        return h(
            "div.plugin-settings",
            {},
            ...plugin.settings.map((setting) =>
                settingField(setting, values[setting.key], (value) => (values[setting.key] = value)),
            ),
            h(
                "div.plugin-settings-actions",
                {},
                h(
                    "button.tool",
                    {
                        type: "button",
                        onclick: () =>
                            this.run(plugins.configure(plugin.id, values), `Saved the settings of ${plugin.name}`),
                    },
                    "Save settings",
                ),
            ),
        );
    }

    calls(plugin) {
        if (!this.listed.developer) return null;
        if (!plugin.calls.length)
            return h("p.plugin-hint", {}, "No call yet. Use the plugin to see each call and its time.");
        return h(
            "table.plugin-calls",
            { "aria-label": `Calls of ${plugin.name}` },
            h("thead", {}, h("tr", {}, ...["Time", "Function", "Took", "Result"].map((title) => h("th", {}, title)))),
            h(
                "tbody",
                {},
                ...[...plugin.calls]
                    .reverse()
                    .map((call) =>
                        h(
                            "tr",
                            { className: call.error ? "fault" : "" },
                            h("td.mono", {}, time(call.at)),
                            h("td.mono", {}, call.function),
                            h("td.number", {}, `${call.took.toFixed(2)} ms`),
                            h("td", {}, call.error ? `line ${call.line ?? "?"}: ${call.error}` : "ok"),
                        ),
                    ),
            ),
        );
    }

    console(plugin) {
        if (!plugin.errors.length)
            return h("div", {}, h("p.plugin-hint", {}, "No error since the plugin was loaded."), this.calls(plugin));
        return h(
            "div",
            {},
            this.calls(plugin),
            h(
                "ol.plugin-console",
                {},
                ...[...plugin.errors]
                    .reverse()
                    .map((fault) =>
                        h(
                            "li.fault",
                            {},
                            h(
                                "span.plugin-where",
                                {},
                                [time(fault.at), fault.function, fault.line && `line ${fault.line}`]
                                    .filter(Boolean)
                                    .join(" · "),
                            ),
                            h("span", {}, fault.message),
                        ),
                    ),
            ),
            h(
                "div.plugin-settings-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.run(plugins.forget(plugin.id)) }, "Clear"),
            ),
        );
    }

    run(work, done) {
        return work.then(
            () => (this.render(), done && toasts.show(done)),
            (error) => toasts.error(error),
        );
    }

    remove(plugin) {
        if (this.#armed !== plugin.id) {
            this.#armed = plugin.id;
            this.render();
            setTimeout(() => this.#armed === plugin.id && ((this.#armed = null), this.render()), ARMED);
            return;
        }
        this.#armed = null;
        this.run(plugins.uninstall(plugin.id), `Uninstalled ${plugin.name}`);
    }

    async pick(options) {
        const picked = await dialog().open({ multiple: false, ...options });
        if (picked) this.add(picked);
    }

    async add(from) {
        if (!String(from ?? "").trim()) return toasts.show("Give a folder, an archive or a git address to install");
        try {
            const installed = await plugins.install(String(from).trim());
            this.source.value = "";
            this.installed(installed, "Installed");
        } catch (error) {
            toasts.error(error);
        }
    }

    reload() {
        return this.run(plugins.reload(), "Reloaded every plugin from its folder");
    }

    develop() {
        const on = !this.listed.developer;
        return this.run(
            plugins.develop(on),
            on ? "Developer mode: plugins installed from a folder reload when you save" : "Developer mode is off",
        );
    }

    protect() {
        const on = !this.listed.safe;
        return this.run(plugins.safe(on), on ? "Safe mode: every plugin is off" : "Safe mode is off, plugins are back");
    }
}
