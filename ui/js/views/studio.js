import { dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { draw } from "../engine/families.js";
import { library, Theme } from "../engine/themes.js";
import { preferences } from "../layout/preferences.js";
import { menu, MenuEntry } from "./menu.js";
import { toasts } from "./toast.js";

const DEBOUNCE = 220;
const PREVIEW = { width: 560, height: 380 };
const FILTERS = [{ name: "Sera theme", extensions: ["json"] }];
const PROJECT = "project:";

export class Studio {
    #timer = 0;

    constructor(root, { title, kinds, className, editors }) {
        this.root = root;
        this.title = title;
        this.kinds = kinds;
        this.draft = this.blank();
        this.shelf = [];
        this.editors = h(`div.${editors}`);
        this.saved = h("select", { "aria-label": "Saved themes", onchange: (e) => this.load(e.target.value) });
        this.name = h("input", { placeholder: "Theme name", "aria-label": "Theme name", oninput: () => this.named() });
        const [[primary, keep], ...more] = this.libraryActions();
        this.shelfBar = h(
            "div.studio-library",
            {},
            this.saved,
            ...this.libraryExtras(),
            this.name,
            h("button.tool", { type: "button", onclick: keep }, primary),
            h(
                "button.tool.studio-more",
                {
                    type: "button",
                    title: "More theme actions",
                    "aria-label": "More theme actions",
                    "aria-haspopup": "menu",
                    onclick: (e) =>
                        menu.below(
                            e.currentTarget,
                            more.map(([text, run]) => new MenuEntry(text, run)),
                        ),
                },
                icon("more"),
            ),
        );
        this.dialog = h(
            `form.dialog.${className}`,
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title,
                onsubmit: (e) => (e.preventDefault(), this.apply()),
                onkeydown: (e) => e.key === "Escape" && (menu.root.hidden ? this.dismiss() : menu.close()),
            },
            h("h2.dialog-title", {}, title),
            this.shelfBar,
            ...this.body(),
            h(
                "div.dialog-actions",
                {},
                ...this.actions().map(([text, run]) => h("button.tool", { type: "button", onclick: run }, text)),
                h("span.spacer"),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                h("button.tool.primary", { type: "submit" }, "Apply"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.dismiss());
    }

    blank() {
        return new Theme();
    }

    libraryExtras() {
        return [];
    }

    libraryActions() {
        return [
            ["Save", () => this.keep()],
            ["Rename", () => this.rename()],
            ["Duplicate", () => this.duplicate()],
            ["Import…", () => this.import()],
            ["Export…", () => this.export()],
            ["Delete", () => this.remove()],
        ];
    }

    body() {
        return [this.editors];
    }

    actions() {
        return [["Reset", () => this.change(null)]];
    }

    show(draft, name = "") {
        this.draft = draft;
        this.root.hidden = false;
        this.name.value = name;
        this.opened = this.signature();
        this.render();
        this.preview();
        this.refresh();
    }

    named() {
        this.draft = this.draft.copy({ name: this.name.value });
    }

    accepts(theme) {
        return this.kinds.includes(theme.kind);
    }

    groups() {
        return [["Yours", "", this.shelf]];
    }

    async refresh(selected = "") {
        const shelf = await library.list().catch((error) => (toasts.error(error), []));
        this.shelf = shelf.filter((theme) => this.accepts(theme));
        const option = (theme, prefix) =>
            h(
                "option",
                { value: prefix + theme.id, selected: prefix + theme.id === selected },
                theme.plugin ? `${theme.name} · ${theme.plugin}` : theme.name,
            );
        this.saved.replaceChildren(
            h("option", { value: "" }, "Saved themes…"),
            ...this.groups()
                .filter(([, prefix, themes]) => prefix === "" || themes.length > 0)
                .map(([label, prefix, themes]) =>
                    h(
                        "optgroup",
                        { label },
                        themes.map((theme) => option(theme, prefix)),
                    ),
                ),
        );
    }

    find(key) {
        return this.shelf.find((theme) => theme.id === key);
    }

    load(key) {
        const theme = this.find(key);
        if (!theme) return;
        this.draft = Theme.of(structuredClone(theme.toJSON()));
        this.name.value = theme.name;
        this.loaded(theme);
        this.render();
        this.change({});
    }

    loaded() {}

    current() {
        return this.draft.copy({ name: this.name.value.trim() || "Untitled theme" });
    }

    async persist(run, message) {
        try {
            const saved = await run();
            await this.refresh(saved.id);
            this.name.value = saved.name;
            toasts.show(message(saved));
        } catch (error) {
            toasts.error(error);
        }
    }

    keep() {
        return this.persist(
            () => library.save(this.current()),
            (saved) => `Saved the theme ${saved.name}`,
        );
    }

    rename() {
        const theme = this.find(this.saved.value);
        if (!theme) return toasts.show("Pick a saved theme to rename");
        return this.persist(
            () => library.rename(theme, this.name.value.trim() || theme.name),
            (saved) => `Renamed ${theme.name} to ${saved.name}`,
        );
    }

    duplicate() {
        return this.persist(
            () => library.duplicate(this.current()),
            (saved) => `Saved a copy as ${saved.name}`,
        );
    }

    async import() {
        const path = await dialog().open({ multiple: false, directory: false, filters: FILTERS });
        if (!path) return;
        try {
            const theme = await library.import(path);
            await this.refresh(theme.id);
            this.accepts(theme)
                ? this.load(theme.id)
                : toasts.show(`Imported ${theme.name}, a different kind of theme`);
        } catch (error) {
            toasts.error(error);
        }
    }

    async export() {
        const theme = this.current();
        const path = await dialog().save({ defaultPath: `${theme.name}.json`, filters: FILTERS });
        if (!path) return;
        await library.export(theme, path).then(
            () => toasts.show(`Exported ${theme.name}`),
            (error) => toasts.error(error),
        );
    }

    async remove() {
        const key = this.saved.value;
        if (!key) return;
        await library.remove(key).catch((error) => toasts.error(error));
        await this.refresh();
    }

    signature() {
        return JSON.stringify(this.current());
    }

    dismiss() {
        this.signature() === this.opened ? this.close() : this.apply();
    }

    close() {
        this.root.hidden = true;
    }

    apply() {
        this.close();
    }

    change(values) {
        this.draft = values ? this.draft.with(values) : this.draft.copy({ values: {} });
        values || this.render();
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.preview(), DEBOUNCE);
    }

    preview() {}

    set(property, value) {
        this.change({ [property.id]: value });
    }

    palette(property, colors = []) {
        const update = (next) => {
            this.set(property, next);
            this.render();
        };
        return h(
            "div.studio-palette",
            {},
            colors.map((color, at) =>
                h(
                    "span.swatch",
                    {},
                    h("input", {
                        type: "color",
                        value: color,
                        "aria-label": `Color ${at + 1}`,
                        oninput: (e) =>
                            this.set(
                                property,
                                (this.draft.values[property.id] ?? []).map((c, i) => (i === at ? e.target.value : c)),
                            ),
                    }),
                    h(
                        "button.close",
                        {
                            type: "button",
                            title: "Remove",
                            onclick: () => update(colors.filter((_, i) => i !== at)),
                        },
                        icon("x"),
                    ),
                ),
            ),
            h(
                "button.tool",
                {
                    type: "button",
                    title: "Add a color",
                    onclick: () => update([...colors, colors.at(-1) ?? "#4f6ef7"]),
                },
                icon("plus"),
            ),
        );
    }

    input(property, value) {
        const kinds = {
            palette: () => this.palette(property, value),
            color: () =>
                h(
                    "span.studio-color",
                    {},
                    h("input", {
                        type: "color",
                        value: value || "#000000",
                        oninput: (e) => this.set(property, e.target.value),
                    }),
                    h(
                        "button.link",
                        { type: "button", onclick: () => (this.set(property, ""), this.render()) },
                        value ? "Clear" : "Default",
                    ),
                ),
            image: () => {
                const file = h("input", {
                    type: "file",
                    hidden: true,
                    accept: property.accept,
                    onchange: (e) => this.picture(property, e.target.files?.[0]),
                });
                return h(
                    "span.studio-logo",
                    {},
                    h(
                        "span.studio-thumb",
                        {},
                        value ? h("img", { src: this.source(value), alt: property.title }) : icon("image"),
                    ),
                    file,
                    h(
                        "button.tool",
                        { type: "button", onclick: (e) => (e.preventDefault(), this.choose(property, file)) },
                        value ? "Replace…" : "Choose…",
                    ),
                    value &&
                        h(
                            "button.link",
                            { type: "button", onclick: () => (this.set(property, ""), this.render()) },
                            "Remove",
                        ),
                );
            },
            range: () => {
                const shown = (v) => `${v}${property.unit ?? ""}`;
                const start = value ?? property.initial ?? property.range.min;
                const readout = h("output.studio-readout", {}, shown(start));
                return h(
                    "span.studio-range",
                    {},
                    h("input", {
                        type: "range",
                        ...property.range,
                        value: start,
                        oninput: (e) => {
                            readout.value = shown(e.target.value);
                            this.set(property, Number(e.target.value));
                        },
                    }),
                    readout,
                );
            },
            text: () => {
                const list = property.suggestions && `suggest-${property.id}`;
                return h(
                    "span.studio-text",
                    {},
                    h("input", {
                        type: "text",
                        value: value ?? "",
                        placeholder: "Default",
                        list,
                        spellcheck: false,
                        oninput: (e) => this.set(property, e.target.value.trim()),
                    }),
                    list &&
                        h(
                            "datalist",
                            { id: list },
                            property.suggestions.map((name) => h("option", { value: name })),
                        ),
                );
            },
            number: () =>
                h("input", {
                    type: "number",
                    min: 0,
                    value: value ?? "",
                    placeholder: "Default",
                    oninput: (e) => this.set(property, e.target.value),
                }),
            select: () =>
                h(
                    "select",
                    { onchange: (e) => this.set(property, e.target.value) },
                    property.choices.map(([id, text]) =>
                        h("option", { value: id, selected: id === (value ?? "") }, text),
                    ),
                ),
        };
        return (kinds[property.input] ?? kinds.number)();
    }

    source(value) {
        return value;
    }

    choose(property, file) {
        file.click();
    }

    picture(property, file) {
        if (!file) return;
        const reader = new FileReader();
        reader.onload = () => {
            this.set(property, String(reader.result));
            this.render();
        };
        reader.readAsDataURL(file);
    }

    editor(property) {
        return h(
            "label.field",
            {},
            h("span", {}, property.title),
            this.input(property, this.draft.values[property.id]),
        );
    }

    render() {
        this.editors.replaceChildren(...this.draft.properties.map((property) => this.editor(property)));
    }
}

export class ThemeStudio extends Studio {
    #ticket = 0;
    #url = null;

    constructor(root) {
        super(root, {
            title: "Theme studio",
            kinds: ["theme", "brand"],
            className: "studio",
            editors: "studio-editors",
        });
    }

    libraryExtras() {
        this.kind = h(
            "select",
            { "aria-label": "Kind", onchange: (e) => this.retype(e.target.value) },
            h("option", { value: "theme" }, "Chart theme"),
            h("option", { value: "brand" }, "Brand kit"),
        );
        return [this.kind];
    }

    libraryActions() {
        const actions = super.libraryActions();
        actions.splice(1, 0, ["Save in project", () => this.keepInProject()]);
        return actions;
    }

    body() {
        this.brandNote = h("p.studio-brand");
        this.frame = h("iframe.studio-preview", { title: "Theme preview", sandbox: "allow-scripts" });
        this.status = h("p.studio-status");
        return [
            this.brandNote,
            h("div.studio-body", {}, this.editors, h("div.studio-stage", {}, this.frame, this.status)),
        ];
    }

    actions() {
        return [
            ...super.actions(),
            ["Use as brand kit", () => this.adopt()],
            ["Stop using the brand kit", () => this.drop()],
        ];
    }

    open() {
        this.kind.value = store.chart.styleKind ?? "theme";
        this.note();
        this.show(
            new Theme({ kind: store.chart.styleKind, values: structuredClone(store.chart.style ?? {}) }),
            store.chart.styleName ?? "",
        );
    }

    retype(kind) {
        this.draft = this.draft.copy({ kind });
        this.render();
        this.change({});
    }

    note() {
        this.brandNote.textContent = store.brand
            ? `Brand kit in use on every chart: ${store.brand.name || "unnamed"}`
            : "No brand kit in use.";
    }

    adopt() {
        const brand = this.current().copy({ kind: "brand" }).toJSON();
        preferences.set("brand", brand);
        store.set({ brand });
        this.kind.value = "brand";
        this.retype("brand");
        this.note();
        toasts.show(`Every chart now uses the brand kit ${brand.name}`);
    }

    drop() {
        preferences.set("brand", null);
        store.set({ brand: null });
        this.note();
        this.change({});
    }

    groups() {
        return [...super.groups(), ["This project", PROJECT, store.themes.map((theme) => new Theme(theme))]];
    }

    find(key) {
        return key.startsWith(PROJECT)
            ? store.themes.map((theme) => new Theme(theme)).find((theme) => PROJECT + theme.id === key)
            : super.find(key);
    }

    loaded(theme) {
        this.kind.value = theme.kind;
    }

    keepInProject() {
        const theme = this.current();
        const id = theme.name
            .toLowerCase()
            .replace(/[^\p{L}\p{N}]+/gu, "-")
            .replace(/^-|-$/g, "");
        const kept = theme.copy({ id }).toJSON();
        store.set({ themes: [...store.themes.filter((t) => t.id !== id), kept] });
        this.refresh(PROJECT + id);
        toasts.show(`Kept the theme ${theme.name} in this project`);
    }

    rename() {
        const key = this.saved.value;
        if (!key.startsWith(PROJECT)) return super.rename();
        store.set({ themes: store.themes.filter((theme) => PROJECT + theme.id !== key) });
        this.keepInProject();
    }

    async remove() {
        const key = this.saved.value;
        if (!key.startsWith(PROJECT)) return super.remove();
        store.set({ themes: store.themes.filter((theme) => PROJECT + theme.id !== key) });
        await this.refresh();
    }

    apply() {
        store.setChart({ style: this.draft.values, styleKind: this.draft.kind, styleName: this.name.value.trim() });
        super.apply();
    }

    async preview() {
        const ticket = ++this.#ticket;
        if (!store.chart.family || store.active === null) {
            this.status.textContent = "Pick a chart to preview the theme";
            return;
        }
        try {
            const html = await draw(PREVIEW.width, PREVIEW.height, {
                ...store.chart,
                style: this.draft.values,
                styleKind: this.draft.kind,
            });
            if (ticket !== this.#ticket) return;
            const previous = this.#url;
            this.#url = URL.createObjectURL(new Blob([html], { type: "text/html" }));
            this.frame.src = this.#url;
            previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
            this.status.textContent = "";
        } catch (error) {
            ticket === this.#ticket && (this.status.textContent = String(error?.message ?? error));
        }
    }
}
