import { call, dialog } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { notebooks } from "../commands/notebooks.js";
import { languages } from "../engine/code.js";
import { recipe } from "../engine/families.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const SIZE = { width: 960, height: 600 };

const EXAMPLE = `import seraplot as sp

chart = sp.bar("Revenue by region", labels=["North", "South", "East", "West"], values=[120, 95, 143, 88])
chart`;

export class CodeDialog {
    #recipe = null;

    constructor(root) {
        this.root = root;
        this.language = h(
            "select",
            { "aria-label": "Language", onchange: () => this.write() },
            languages.all().map((language) => h("option", { value: language.id }, language.title)),
        );
        this.source = h("textarea.code-source", {
            spellcheck: false,
            "aria-label": "Chart code",
            oninput: () => this.sync(),
            onkeydown: (e) => this.key(e),
        });
        this.status = h("p.code-status", { role: "status" });
        this.copy = h("button.tool", { type: "button", onclick: () => this.copied() }, "Copy");
        this.save = h("button.tool", { type: "button", onclick: () => this.saved() }, "Save…");
        this.cell = h("button.tool", { type: "button", onclick: () => this.placed() }, "Add to notebook");
        this.apply = h("button.tool.primary", { type: "button", onclick: () => this.applied() }, "Open as chart");
        this.title = h("h2.dialog-title", {}, "Chart code");
        this.dialog = h(
            "div.dialog.code",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Chart code",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("header.code-head", {}, this.title, h("label.field", {}, h("span", {}, "language"), this.language)),
            this.source,
            this.status,
            h(
                "div.dialog-actions",
                {},
                this.copy,
                this.save,
                this.cell,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.apply,
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    get chosen() {
        return languages.get(this.language.value);
    }

    get origin() {
        const origin = store.chart.origin;
        const linked = origin?.dataset === store.active && store.notebook?.path === origin.path;
        return linked && notebooks.cells[origin.cell] ? origin : null;
    }

    async open() {
        const stage = document.querySelector(".chart-stage");
        const size = stage?.clientWidth ? { width: stage.clientWidth, height: stage.clientHeight } : SIZE;
        this.#recipe = await recipe(size.width, size.height, undefined, undefined, { exporting: true });
        this.title.textContent = "Chart code";
        this.language.disabled = false;
        const wanted = preferences.get("code", "python");
        this.language.value = languages.has(wanted) ? wanted : "python";
        this.show();
        this.write();
    }

    blank() {
        this.#recipe = null;
        this.title.textContent = "Chart from Python code";
        this.language.value = "python";
        this.language.disabled = true;
        this.source.value = EXAMPLE;
        this.show();
        this.sync();
        this.source.select();
    }

    show() {
        this.root.hidden = false;
        this.source.focus();
    }

    close() {
        this.root.hidden = true;
    }

    write() {
        if (!this.#recipe) return;
        preferences.set("code", this.chosen.id);
        this.source.value = this.notebook ? this.chosen.cell(this.#recipe) : this.chosen.source(this.#recipe);
        this.source.scrollTop = 0;
        this.sync();
    }

    get notebook() {
        return store.notebook !== null && this.chosen.id === "python";
    }

    sync() {
        const origin = this.origin;
        this.apply.hidden = !this.chosen.readable;
        this.save.hidden = this.copy.hidden = !this.#recipe;
        this.cell.hidden = !this.notebook;
        this.cell.textContent = origin ? `Update cell ${origin.cell + 1}` : "Add to notebook";
        this.status.className = "code-status";
        this.status.textContent = this.#recipe
            ? `${this.source.value.split("\n").length} lines · edit the code and open it as a chart to keep working in the studio`
            : "Paste SeraPlot code with literal values, such as a chart from a notebook";
    }

    fail(error) {
        this.status.className = "code-status failed";
        this.status.textContent = String(error?.message ?? error);
    }

    key(event) {
        if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            this.applied();
        } else if (event.key === "Tab" && !event.shiftKey) {
            event.preventDefault();
            this.source.setRangeText("    ", this.source.selectionStart, this.source.selectionEnd, "end");
        }
    }

    async copied() {
        await navigator.clipboard.writeText(this.source.value);
        toasts.show(`${this.chosen.title} code copied`);
    }

    async saved() {
        const language = this.chosen;
        const name = (store.chart.title || "chart").replace(/[\\/:*?"<>|]/g, "");
        const path = await dialog().save({
            defaultPath: `${name}.${language.extension}`,
            filters: [{ name: `${language.title} code`, extensions: [language.extension] }],
        });
        if (!path) return;
        const saved = await call("export.text", { path, text: this.source.value });
        toasts.show(`Saved ${saved.path} · ${bytes(saved.bytes)}`);
    }

    placed() {
        const origin = this.origin;
        const index = notebooks.place(this.source.value, origin?.cell);
        const linked = { path: store.notebook.path, cell: index, dataset: store.active };
        store.set({ mode: "notebook", chart: { ...store.chart, origin: linked } });
        this.close();
        toasts.show(origin ? `Updated cell ${index + 1}` : `Added the chart as cell ${index + 1}`);
    }

    async applied() {
        try {
            await actions.chartFrom(this.source.value, this.#recipe ? this.origin : null);
            this.close();
        } catch (error) {
            this.fail(error);
        }
    }
}
