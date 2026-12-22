import { call, dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { CHOICES, blocks, choice, sheets, webpage } from "../notebook/report.js";
import { toasts } from "./toast.js";

const PREVIEW = 160;

const FORMATS = [
    [
        "html",
        "Web page",
        "Export HTML…",
        async (title, subtitle, pieces) => ({ html: webpage(title, subtitle, pieces) }),
    ],
    [
        "pdf",
        "PDF document",
        "Export PDF…",
        async (title, subtitle, pieces) => ({ pages: await sheets(title, subtitle, pieces) }),
    ],
];

const KINDS = new Map([
    ["code", "py"],
    ["markdown", "md"],
]);

const first = (cell) =>
    notebooks
        .source(cell)
        .split("\n")
        .map((line) => line.trim())
        .find(Boolean) ?? "Empty cell";

const heading = (cells) =>
    cells
        .filter((cell) => cell.cell_type === "markdown")
        .map((cell) => /^#\s+(.+)$/m.exec(notebooks.source(cell))?.[1]?.trim())
        .find(Boolean);

export class ReportDialog {
    #timer = 0;

    constructor(root) {
        this.root = root;
        this.title = h("input.report-title", {
            type: "text",
            "aria-label": "Report title",
            oninput: () => {
                notebooks.configure({ title: this.title.value });
                this.refresh();
            },
        });
        this.code = h("input", {
            type: "checkbox",
            onchange: () => {
                notebooks.configure({ code: this.code.checked });
                this.paint();
            },
        });
        this.list = h("ol.report-cells", { "aria-label": "Cells in the report" });
        this.preview = h("iframe.report-preview", { sandbox: "allow-scripts", title: "Report preview" });
        this.status = h("span.report-status", { role: "status" });
        this.buttons = FORMATS.map(([format, , label]) =>
            h(
                `button.tool${format === "pdf" ? ".primary" : ""}`,
                { type: "button", onclick: () => this.save(format) },
                icon("download"),
                label,
            ),
        );
        this.dialog = h(
            "div.dialog.report",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Notebook report",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Notebook report"),
            h(
                "p.dialog-text",
                {},
                "Turn the notebook into a document to share: a web page with live charts, or a PDF. Choose what each cell shows.",
            ),
            h(
                "div.report-body",
                {},
                h(
                    "div.report-side",
                    {},
                    h("label.report-field", {}, "Title", this.title),
                    h("label.report-toggle", {}, this.code, "Show code by default"),
                    this.list,
                ),
                this.preview,
            ),
            h(
                "div.dialog-actions",
                {},
                this.status,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                ...this.buttons,
            ),
        );
        this.root.append(this.dialog);
    }

    get name() {
        return store.notebook.name.replace(/\.ipynb$/i, "");
    }

    get heading() {
        return notebooks.report.title || heading(notebooks.cells) || this.name;
    }

    get subtitle() {
        const day = new Date().toLocaleDateString([], { year: "numeric", month: "long", day: "numeric" });
        return `From ${store.notebook.name} · ${day}`;
    }

    get pieces() {
        return blocks(notebooks.cells, notebooks.report, this.heading);
    }

    async open() {
        if (!store.notebook) return toasts.show("Open a notebook first");
        await notebooks.flush();
        const settings = notebooks.report;
        this.title.value = settings.title;
        this.title.placeholder = heading(notebooks.cells) || this.name;
        this.code.checked = settings.code;
        this.status.textContent = "";
        this.paint();
        this.root.hidden = false;
        this.title.focus();
    }

    close() {
        clearTimeout(this.#timer);
        this.root.hidden = true;
        this.preview.srcdoc = "";
    }

    paint() {
        const settings = notebooks.report;
        this.list.replaceChildren(
            ...notebooks.cells.map((cell, index) => {
                const kind = cell.cell_type === "code" ? "code" : "markdown";
                const picked = choice(cell, settings);
                const select = h(
                    "select.report-choice",
                    {
                        "aria-label": `Cell ${index + 1} in the report`,
                        onchange: () => {
                            const fallback = choice({ cell_type: kind }, settings);
                            notebooks.include(index, select.value === fallback ? null : select.value);
                            this.paint();
                        },
                    },
                    ...CHOICES.get(kind).map(([id, title]) =>
                        h("option", { value: id, selected: id === picked }, title),
                    ),
                );
                return h(
                    "li.report-cell",
                    { dataset: { part: picked } },
                    h("span.report-index", {}, String(index + 1)),
                    h("span.report-kind", {}, KINDS.get(kind)),
                    h("span.report-label", { title: notebooks.source(cell) }, first(cell)),
                    select,
                );
            }),
        );
        this.refresh();
    }

    refresh() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => {
            this.preview.srcdoc = webpage(this.heading, this.subtitle, this.pieces);
        }, PREVIEW);
    }

    async save(format) {
        const [, label, , make] = FORMATS.find(([id]) => id === format);
        const target = await dialog().save({
            defaultPath: `${this.name}.${format}`,
            filters: [{ name: label, extensions: [format] }],
        });
        if (!target) return;
        this.buttons.forEach((button) => (button.disabled = true));
        this.status.textContent = `Preparing the ${label.toLowerCase()}…`;
        try {
            const payload = await make(this.heading, this.subtitle, this.pieces);
            const saved = await call("notebooks.report", { target, format, ...payload });
            this.status.textContent = `Saved ${saved.file}`;
            toasts.show(`Saved ${saved.path}`);
        } catch (error) {
            this.status.textContent = "";
            toasts.error(error);
        } finally {
            this.buttons.forEach((button) => (button.disabled = false));
        }
    }
}
