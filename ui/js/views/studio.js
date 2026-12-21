import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { draw } from "../engine/families.js";
import { Theme } from "../engine/themes.js";

const DEBOUNCE = 220;
const PREVIEW = { width: 560, height: 380 };

export class ThemeStudio {
    #timer = 0;
    #ticket = 0;
    #url = null;

    constructor(root) {
        this.root = root;
        this.draft = new Theme();
        this.editors = h("div.studio-editors");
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
            h("div.studio-body", {}, this.editors, h("div.studio-stage", {}, this.frame, this.status)),
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.change(null) }, "Reset"),
                h("span.spacer"),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                h("button.tool.primary", { type: "submit" }, "Apply"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        this.draft = new Theme({ values: structuredClone(store.chart.style ?? {}) });
        this.root.hidden = false;
        this.render();
        this.preview();
    }

    close() {
        this.root.hidden = true;
    }

    apply() {
        store.setChart({ style: this.draft.values });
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
            const html = await draw(PREVIEW.width, PREVIEW.height, { ...store.chart, style: this.draft.values });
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
