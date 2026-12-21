import { dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { draw } from "../engine/families.js";
import { library, Theme } from "../engine/themes.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const DEBOUNCE = 220;
const PREVIEW = { width: 560, height: 380 };
const FILTERS = [{ name: "Sera theme", extensions: ["json"] }];
const PROJECT = "project:";

export class ThemeStudio {
    #timer = 0;
    #ticket = 0;
    #url = null;

    constructor(root) {
        this.root = root;
        this.draft = new Theme();
        this.editors = h("div.studio-editors");
        this.saved = h("select", { "aria-label": "Saved themes", onchange: (e) => this.load(e.target.value) });
        this.kind = h(
            "select",
            { "aria-label": "Kind", onchange: (e) => this.retype(e.target.value) },
            h("option", { value: "theme" }, "Chart theme"),
            h("option", { value: "brand" }, "Brand kit"),
        );
        this.brandNote = h("p.studio-brand");
        this.name = h("input", { placeholder: "Theme name", "aria-label": "Theme name", oninput: () => this.named() });
        this.shelf = [];
        this.shelfBar = h(
            "div.studio-library",
            {},
            this.saved,
            this.kind,
            this.name,
            h("button.tool", { type: "button", onclick: () => this.keep() }, "Save"),
            h("button.tool", { type: "button", onclick: () => this.keepInProject() }, "Save in project"),
            h("button.tool", { type: "button", onclick: () => this.import() }, "Import…"),
            h("button.tool", { type: "button", onclick: () => this.export() }, "Export…"),
            h("button.tool", { type: "button", onclick: () => this.remove() }, "Delete"),
        );
        this.frame = h("iframe.studio-preview", { title: "Theme preview", sandbox: "allow-scripts" });
        this.status = h("p.studio-status");
        this.dialog = h(
            "form.dialog.studio",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Theme studio",
                onsubmit: (e) => (e.preventDefault(), this.apply()),
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Theme studio"),
            this.shelfBar,
            this.brandNote,
            h("div.studio-body", {}, this.editors, h("div.studio-stage", {}, this.frame, this.status)),
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.change(null) }, "Reset"),
                h("button.tool", { type: "button", onclick: () => this.adopt() }, "Use as brand kit"),
                h("button.tool", { type: "button", onclick: () => this.drop() }, "Stop using the brand kit"),
                h("span.spacer"),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                h("button.tool.primary", { type: "submit" }, "Apply"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        this.draft = new Theme({ kind: store.chart.styleKind, values: structuredClone(store.chart.style ?? {}) });
        this.root.hidden = false;
        this.name.value = store.chart.styleName ?? "";
        this.kind.value = this.draft.kind;
        this.note();
        this.render();
        this.preview();
        this.refresh();
    }

    retype(kind) {
        this.draft = new Theme({ ...this.draft, kind });
        this.render();
        this.change({});
    }

    note() {
        this.brandNote.textContent = store.brand
            ? `Brand kit in use on every chart: ${store.brand.name || "unnamed"}`
            : "No brand kit in use.";
    }

    adopt() {
        const brand = new Theme({ ...this.current(), kind: "brand" }).toJSON();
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

    named() {
        this.draft = new Theme({ ...this.draft, name: this.name.value });
    }

    async refresh(selected = "") {
        this.shelf = await library.list().catch((error) => (toasts.error(error), []));
        const option = (theme, prefix = "") =>
            h("option", { value: prefix + theme.id, selected: prefix + theme.id === selected }, theme.name);
        this.saved.replaceChildren(
            h("option", { value: "" }, "Saved themes…"),
            h(
                "optgroup",
                { label: "Yours" },
                this.shelf.map((theme) => option(theme)),
            ),
            store.themes.length > 0 &&
                h(
                    "optgroup",
                    { label: "This project" },
                    store.themes.map((theme) => option(theme, PROJECT)),
                ),
        );
    }

    find(key) {
        return key.startsWith(PROJECT)
            ? store.themes.map((theme) => new Theme(theme)).find((theme) => PROJECT + theme.id === key)
            : this.shelf.find((theme) => theme.id === key);
    }

    load(key) {
        const theme = this.find(key);
        if (!theme) return;
        this.draft = new Theme(structuredClone(theme.toJSON()));
        this.name.value = theme.name;
        this.kind.value = theme.kind;
        this.render();
        this.change({});
    }

    current() {
        return new Theme({ ...this.draft, name: this.name.value.trim() || "Untitled theme" });
    }

    async keep() {
        try {
            const saved = await library.save(this.current());
            await this.refresh(saved.id);
            toasts.show(`Saved the theme ${saved.name}`);
        } catch (error) {
            toasts.error(error);
        }
    }

    keepInProject() {
        const theme = this.current();
        const id = theme.name
            .toLowerCase()
            .replace(/[^\p{L}\p{N}]+/gu, "-")
            .replace(/^-|-$/g, "");
        const kept = new Theme({ ...theme, id }).toJSON();
        store.set({ themes: [...store.themes.filter((t) => t.id !== id), kept] });
        this.refresh(PROJECT + id);
        toasts.show(`Kept the theme ${theme.name} in this project`);
    }

    async import() {
        const path = await dialog().open({ multiple: false, directory: false, filters: FILTERS });
        if (!path) return;
        try {
            const theme = await library.import(path);
            await this.refresh(theme.id);
            this.load(theme.id);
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
        if (key.startsWith(PROJECT)) {
            store.set({ themes: store.themes.filter((theme) => PROJECT + theme.id !== key) });
        } else {
            await library.remove(key).catch((error) => toasts.error(error));
        }
        await this.refresh();
    }

    close() {
        this.root.hidden = true;
    }

    apply() {
        store.setChart({ style: this.draft.values, styleKind: this.draft.kind, styleName: this.name.value.trim() });
        this.close();
    }

    change(values) {
        this.draft = values ? this.draft.with(values) : new Theme({ ...this.draft, values: {} });
        values || this.render();
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.preview(), DEBOUNCE);
    }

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
            image: () =>
                h(
                    "span.studio-logo",
                    {},
                    value && h("img", { src: value, alt: "Logo" }),
                    h("input", {
                        type: "file",
                        accept: "image/png,image/jpeg,image/svg+xml,image/webp",
                        onchange: (e) => this.picture(property, e.target.files?.[0]),
                    }),
                    value &&
                        h(
                            "button.link",
                            { type: "button", onclick: () => (this.set(property, ""), this.render()) },
                            "Remove",
                        ),
                ),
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
