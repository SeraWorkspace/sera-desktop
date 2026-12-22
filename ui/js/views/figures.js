import { call, dialog } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { exporters } from "../engine/exporters.js";
import { charts } from "../notebook/charts.js";
import { toasts } from "./toast.js";

const FRAME =
    "<style>html,body{margin:0;height:100%;background:#fff}body{display:grid;place-items:center}svg,img{max-width:100%;max-height:100vh}</style>";

const STAGES = new Map([
    [true, (found) => h("img.figure-image", { src: `data:${found.mime};base64,${found.content.trim()}`, alt: "" })],
    [
        false,
        (found) => {
            const frame = h("iframe.figure-frame", { sandbox: "allow-scripts", title: "Chart" });
            frame.srcdoc = FRAME + found.content;
            return frame;
        },
    ],
]);

const title = (found) => `Cell [${found.count ?? " "}] · ${found.label}`;

const RENDERED = ["png", "svg", "pdf", "html"];
const SIZE = { width: 1200, height: 720 };

const FORMATS = new Map([
    [
        "text/html",
        (found) =>
            RENDERED.map((id) => exporters.get(id)).map((exporter) => [
                exporter.extension,
                exporter.title,
                async (path) => call(exporter.endpoint, { path, ...(await exporter.produce(found.content, SIZE)) }),
            ]),
    ],
]);

const direct = (found) => [
    [
        found.extension,
        found.label,
        (target) =>
            call("notebooks.export", { target, content: found.content }).then((saved) => ({ path: saved.target })),
    ],
];

export class FiguresDialog {
    #found = [];
    #selected = 0;

    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.list = h("ul.figure-list", { role: "listbox", "aria-label": "Charts" });
        this.stage = h("div.figure-stage");
        this.saving = h("button.tool.primary", { type: "button", onclick: () => this.save() }, "Save as…");
        this.dialog = h(
            "div.dialog.figures",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Notebook charts",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Notebook charts"),
            this.intro,
            h("div.figure-body", {}, this.list, this.stage),
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.saving,
            ),
        );
        this.root.append(this.dialog);
    }

    get current() {
        return this.#found[this.#selected] ?? null;
    }

    open(cell = null, output = null) {
        if (!store.notebook) return toasts.show("Open a notebook first");
        this.#found = charts(store.notebook.notebook.cells);
        const at = this.#found.findIndex((found) => found.cell === cell && found.output === output);
        this.#selected = Math.max(0, at);
        this.paint();
        this.root.hidden = false;
        (this.current ? this.saving : this.dialog.querySelector("button")).focus();
    }

    close() {
        this.root.hidden = true;
        this.stage.replaceChildren();
    }

    paint() {
        const total = this.#found.length;
        this.intro.textContent = total
            ? `${total} chart${total === 1 ? "" : "s"} in ${store.notebook.name}. Save one as a file without touching the notebook.`
            : "No charts yet. Images, SVG drawings and interactive charts that cells display show up here.";
        this.list.replaceChildren(
            ...this.#found.map((found, at) =>
                h(
                    "li.figure-item",
                    {
                        role: "option",
                        tabindex: "0",
                        "aria-selected": String(at === this.#selected),
                        onclick: () => this.select(at),
                        onkeydown: (e) => (e.key === "Enter" || e.key === " ") && this.select(at),
                    },
                    title(found),
                ),
            ),
        );
        this.stage.replaceChildren(...(this.current ? [STAGES.get(this.current.binary)(this.current)] : []));
        this.saving.disabled = !this.current;
    }

    select(at) {
        this.#selected = at;
        this.paint();
    }

    async save() {
        const found = this.current;
        if (!found) return;
        const stem = store.notebook.name.replace(/\.ipynb$/i, "");
        const formats = (FORMATS.get(found.mime) ?? direct)(found);
        const target = await dialog().save({
            defaultPath: `${stem}-cell-${found.cell + 1}.${formats[0][0]}`,
            filters: formats.map(([extension, name]) => ({ name, extensions: [extension] })),
        });
        if (!target) return;
        const extension = target.split(".").pop().toLowerCase();
        const [, , write] = formats.find(([known]) => known === extension) ?? formats[0];
        try {
            const saved = await write(target);
            toasts.show(`Saved ${saved.path}`);
        } catch (error) {
            toasts.error(error);
        }
    }
}
