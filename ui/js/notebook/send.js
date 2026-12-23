import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { bridge, bound, libraryTitle, variableFor } from "./bridge.js";
import { toasts } from "../views/toast.js";

const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;
const RESERVED = new Set([
    "def",
    "class",
    "for",
    "if",
    "in",
    "is",
    "not",
    "and",
    "or",
    "None",
    "True",
    "False",
    "import",
]);
const LIBRARIES = ["pandas", "polars"];

const SHAPES = [
    [false, "As shown in the app", (d) => `${count(d.rows)} rows · ${steps(d)}`],
    [true, "Raw file", (d) => `${count(d.fileRows ?? d.rows)} rows, no filter or process`],
];

const steps = (d) => {
    const total = (d.processes ?? 0) + (d.scripts ?? 0);
    return total ? `${total} app step${total === 1 ? "" : "s"} applied` : "nothing filtered yet";
};

export class SendDialog {
    #raw = false;
    #library = "pandas";

    constructor(root) {
        this.root = root;
        this.dataset = h("select.send-dataset", { "aria-label": "Dataset", onchange: () => this.pick() });
        this.variable = h("input.send-variable", {
            type: "text",
            spellcheck: false,
            autocomplete: "off",
            "aria-label": "Variable name",
            oninput: () => this.check(),
        });
        this.problem = h("span.send-problem", { role: "alert" });
        this.libraries = h("div.send-choice", { role: "radiogroup", "aria-label": "Library" });
        this.shapes = h("div.send-shapes", { role: "radiogroup", "aria-label": "Data" });
        this.target = h("p.send-target");
        this.button = h("button.tool.primary", { type: "button", onclick: () => this.submit() }, "Send");
        this.dialog = h(
            "form.dialog.send",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Send to a notebook",
                onsubmit: (event) => {
                    event.preventDefault();
                    this.submit();
                },
                onkeydown: (event) => event.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Send to a notebook"),
            h(
                "p.dialog-text",
                {},
                "The data lands in the kernel as a variable, through an Arrow file in the cache, not a copy through JSON. ",
                "A linked cell keeps the code that rebuilds it, so Jupyter still runs the notebook on its own.",
            ),
            h(
                "div.send-grid",
                {},
                h("label.send-label", {}, "Dataset"),
                this.dataset,
                h("label.send-label", {}, "Variable"),
                h("div.send-name", {}, this.variable, this.problem),
                h("span.send-label", {}, "Library"),
                this.libraries,
                h("span.send-label", {}, "Data"),
                this.shapes,
            ),
            this.target,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
    }

    open(id = store.active, options = {}) {
        if (!store.datasets.length) return toasts.show("Open a dataset first");
        const chosen = store.datasets.find((d) => d.id === id) ?? store.datasets[0];
        this.dataset.replaceChildren(
            ...store.datasets.map((d) =>
                h(
                    "option",
                    { value: String(d.id), selected: d.id === chosen.id },
                    d.producer ? `${d.name} · ${d.producer.notebook}` : d.name,
                ),
            ),
        );
        this.#raw = Boolean(options.raw);
        this.#library = options.library || this.#library;
        this.variable.value = options.name ?? this.suggest(chosen);
        this.root.hidden = false;
        bridge.warm(this.#library);
        this.paint();
        this.variable.focus();
        this.variable.select();
    }

    close() {
        this.root.hidden = true;
    }

    get chosen() {
        return store.datasets.find((d) => String(d.id) === this.dataset.value) ?? null;
    }

    suggest(dataset) {
        const taken = new Set(bridge.links.map(([bind]) => bind.variable));
        const linked = bridge.links.find(([bind]) => bind.source === dataset.path);
        if (linked) return linked[0].variable;
        const base = taken.has("df") ? variableFor(dataset) : "df";
        return taken.has(base) ? `${base}_2` : base;
    }

    pick() {
        this.variable.value = this.suggest(this.chosen);
        this.paint();
    }

    check() {
        const name = this.variable.value.trim();
        const problem = !name
            ? "Name the variable"
            : !NAME.test(name) || RESERVED.has(name)
              ? "Letters, digits and _ only, not starting with a digit"
              : "";
        const replaced = notebooks().find((cell) => bound(cell)?.variable === name);
        this.problem.textContent = problem || (replaced ? "Replaces the linked cell of the same name" : "");
        this.problem.classList.toggle("bad", Boolean(problem));
        this.button.disabled = Boolean(problem);
        return !problem;
    }

    paint() {
        const dataset = this.chosen;
        this.libraries.replaceChildren(
            ...LIBRARIES.map((id) =>
                h(
                    "button.chip",
                    {
                        type: "button",
                        role: "radio",
                        "aria-checked": String(id === this.#library),
                        className: id === this.#library ? "chip on" : "chip",
                        onclick: () => {
                            this.#library = id;
                            this.paint();
                        },
                    },
                    libraryTitle(id),
                ),
            ),
        );
        this.shapes.replaceChildren(
            ...SHAPES.map(([raw, title, detail]) =>
                h(
                    "button.send-shape",
                    {
                        type: "button",
                        role: "radio",
                        "aria-checked": String(raw === this.#raw),
                        className: raw === this.#raw ? "send-shape on" : "send-shape",
                        onclick: () => {
                            this.#raw = raw;
                            this.paint();
                        },
                    },
                    h("strong", {}, title),
                    h("span", {}, dataset ? detail(dataset) : ""),
                ),
            ),
        );
        this.target.replaceChildren(
            icon("code"),
            store.notebook
                ? h("span", {}, "Into ", h("strong", {}, store.notebook.name), ", as the first cells")
                : h("span", {}, "Into a new notebook, you choose where to save it"),
        );
        this.check();
    }

    async submit() {
        if (!this.check() || !this.chosen) return;
        const request = {
            id: this.chosen.id,
            name: this.variable.value.trim(),
            library: this.#library,
            raw: this.#raw,
        };
        this.button.disabled = true;
        try {
            this.close();
            const started = performance.now();
            const ok = await bridge.send(request);
            ok &&
                toasts.show(
                    `${request.name} is in ${store.notebook.name} · ${Math.round(performance.now() - started)} ms`,
                );
        } catch (error) {
            toasts.error(error);
        } finally {
            this.button.disabled = false;
        }
    }
}

const notebooks = () => store.notebook?.notebook.cells ?? [];
