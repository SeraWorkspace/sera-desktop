import { h, icon } from "../core/dom.js";
import { markdown } from "../core/markdown.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { render } from "../notebook/outputs.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const INDENT = "    ";

const tool = (glyph, title, run) =>
    h(
        "button.tool.icon-only",
        {
            type: "button",
            title,
            "aria-label": title,
            onclick: (event) => {
                event.stopPropagation();
                Promise.resolve(run()).catch((error) => toasts.error(error));
            },
        },
        icon(glyph),
    );

const CELL_TOOLS = [
    ["play", "Run cell (Shift+Enter)", (index) => notebooks.run(index)],
    ["arrow-up", "Move up", (index) => notebooks.move(index, -1)],
    ["arrow-down", "Move down", (index) => notebooks.move(index, 1)],
    ["copy", "Duplicate", (index) => notebooks.duplicate(index)],
    ["x", "Delete", (index) => notebooks.remove(index)],
];

function grow(area) {
    area.style.height = "auto";
    area.style.height = `${area.scrollHeight + 2}px`;
}

export class NotebookView extends View {
    constructor(root) {
        super(root, ["notebook", "cell", "picked", "running", "editing"]);
    }

    render() {
        const notebook = store.notebook;
        if (!notebook) return this.fill(h("p.notebook-empty", {}, "Open a .ipynb file or create a notebook."));
        const focused = document.activeElement?.closest?.(".notebook-cell")?.dataset.index;
        this.fill(
            h(
                "div.notebook",
                {},
                this.header(notebook),
                h(
                    "ol.notebook-cells",
                    { role: "list", "aria-label": "Cells" },
                    notebook.notebook.cells.map((cell, index) => this.cell(cell, index)),
                ),
                h(
                    "div.notebook-add",
                    {},
                    h(
                        "button.tool",
                        { type: "button", onclick: () => notebooks.add("code", notebooks.cells.length) },
                        icon("plus"),
                        "Code",
                    ),
                    h(
                        "button.tool",
                        { type: "button", onclick: () => notebooks.add("markdown", notebooks.cells.length) },
                        icon("plus"),
                        "Markdown",
                    ),
                ),
            ),
        );
        const target = store.focus ?? (focused === undefined ? null : Number(focused));
        store.focus = null;
        target !== null && this.root.querySelector(`.notebook-cell[data-index="${target}"] textarea`)?.focus();
    }

    header(notebook) {
        const kernel = notebook.kernel ?? {};
        return h(
            "header.notebook-head",
            {},
            h("strong.notebook-name", { title: notebook.path }, notebook.name),
            h(
                "span.notebook-kernel",
                { className: `notebook-kernel${kernel.running ? " on" : ""}` },
                `${kernel.running ? "Kernel running" : "Kernel idle"} · ${kernel.interpreter ?? "python"}`,
            ),
            h(
                "div.notebook-tools",
                {},
                h(
                    "button.tool.primary",
                    { type: "button", onclick: () => notebooks.runAll() },
                    icon("play"),
                    "Run all",
                ),
                h("button.tool", { type: "button", onclick: () => notebooks.runSelected() }, "Run selected"),
                h("button.tool", { type: "button", onclick: () => notebooks.restart() }, icon("reset"), "Restart"),
            ),
        );
    }

    cell(cell, index) {
        const selected = store.cell === index;
        const picked = store.picked.includes(index);
        const running = store.running.includes(index);
        const code = cell.cell_type === "code";
        const editing = code || store.editing === index || !notebooks.source(cell).trim();
        return h(
            "li.notebook-cell",
            {
                className: `notebook-cell ${cell.cell_type}${selected ? " selected" : ""}${picked ? " picked" : ""}${running ? " running" : ""}`,
                dataset: { index: String(index) },
                "aria-current": selected ? "true" : null,
                onclick: (event) => notebooks.select(index, event.shiftKey || event.ctrlKey || event.metaKey),
            },
            h(
                "div.cell-gutter",
                { "aria-label": running ? "Running" : `Execution ${cell.execution_count ?? "none"}` },
                code ? (running ? "[*]" : `[${cell.execution_count ?? " "}]`) : "",
            ),
            h(
                "div.cell-main",
                {},
                editing ? this.editor(cell, index) : this.preview(cell, index),
                code && this.outputs(cell),
            ),
            h(
                "div.cell-tools",
                {},
                ...CELL_TOOLS.map(([glyph, title, run]) => tool(glyph, title, () => run(index))),
                h(
                    "select.cell-kind",
                    {
                        "aria-label": "Cell type",
                        onclick: (event) => event.stopPropagation(),
                        onchange: (event) => notebooks.convert(index, event.target.value),
                    },
                    ["code", "markdown"].map((kind) =>
                        h(
                            "option",
                            { value: kind, selected: kind === cell.cell_type },
                            kind === "code" ? "Code" : "Markdown",
                        ),
                    ),
                ),
            ),
        );
    }

    editor(cell, index) {
        const area = h("textarea.cell-source", {
            spellcheck: false,
            rows: 1,
            "aria-label": `Cell ${index + 1} source`,
            value: notebooks.source(cell),
            oninput: () => {
                notebooks.edit(index, area.value);
                grow(area);
            },
            onfocus: () => store.cell === index || store.set({ cell: index, picked: [] }),
            onkeydown: (event) => this.key(event, area, index),
        });
        area.value = notebooks.source(cell);
        requestAnimationFrame(() => grow(area));
        return area;
    }

    preview(cell, index) {
        const node = h("div.cell-markdown.markdown", {
            tabindex: "0",
            title: "Double-click to edit",
            ondblclick: () => store.set({ editing: index, cell: index }),
            onkeydown: (event) => event.key === "Enter" && store.set({ editing: index, cell: index }),
        });
        node.innerHTML = markdown(notebooks.source(cell));
        return node;
    }

    outputs(cell) {
        const shown = (cell.outputs ?? []).map(render).filter(Boolean);
        const elapsed = cell.metadata?.sera?.elapsed;
        return h(
            "div.cell-outputs",
            { "aria-live": "polite" },
            ...shown,
            elapsed !== undefined && h("span.cell-elapsed", {}, `${(elapsed * 1000).toFixed(0)} ms`),
        );
    }

    key(event, area, index) {
        if (event.key === "Enter" && event.shiftKey) {
            event.preventDefault();
            notebooks.advance().catch((error) => toasts.error(error));
        } else if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            notebooks.run(index).catch((error) => toasts.error(error));
        } else if (event.key === "Tab" && !event.shiftKey) {
            event.preventDefault();
            area.setRangeText(INDENT, area.selectionStart, area.selectionEnd, "end");
            notebooks.edit(index, area.value);
        } else if (event.key === "Escape") {
            area.blur();
            store.set({ editing: null });
        }
    }
}
