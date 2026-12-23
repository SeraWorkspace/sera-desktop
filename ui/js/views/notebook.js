import { h, icon } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { markdown } from "../core/markdown.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { notebooks } from "../commands/notebooks.js";
import { commands } from "../commands/registry.js";
import { painted } from "../engine/syntax.js";
import { chart } from "../notebook/charts.js";
import { pins } from "../notebook/pins.js";
import { generator } from "../notebook/generated.js";
import { banner } from "../notebook/links.js";
import { bridge, reveal } from "../notebook/bridge.js";
import { follower } from "../notebook/live.js";
import { steps } from "../notebook/steps.js";
import { stale } from "../notebook/graph.js";
import { render } from "../notebook/outputs.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const INDENT = "    ";
const TONES = 6;

const SHARING = new Map([
    [true, ["shared", "Shared", "Shared in live sessions, click to make it private"]],
    [false, ["private", "Private", "Only you see it in live sessions, click to share it"]],
]);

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

const always = () => true;
const CHART = /\b(?:sp|seraplot)\.\w+\s*\(/;

const studio = (index) =>
    actions.chartFrom(notebooks.source(notebooks.cells[index]), { path: store.notebook.path, cell: index });

const CELL_TOOLS = [
    ["play", "Run cell (Shift+Enter)", (index) => notebooks.run(index), (running) => !running],
    [
        "chart",
        "Edit this chart in the studio",
        studio,
        (running, cell) => cell.cell_type === "code" && CHART.test(notebooks.source(cell)),
    ],
    [
        "grid",
        "Pin the output to the dashboard",
        (index) => pins.pin(index),
        (running, cell) => !running && Boolean(cell.outputs?.length) && !pins.pinned(cell),
    ],
    ["eye-off", "Unpin from the dashboard", (index) => pins.unpin(index), (running, cell) => pins.pinned(cell)],
    ["stop", "Interrupt", () => notebooks.interrupt(), (running) => running],
    ["arrow-up", "Move up", (index) => notebooks.move(index, -1), always],
    ["arrow-down", "Move down", (index) => notebooks.move(index, 1), always],
    ["copy", "Duplicate", (index) => notebooks.duplicate(index), always],
    ["x", "Delete", (index) => notebooks.remove(index), always],
];

const STATES = [
    ["running", () => h("span.cell-spinner"), "Running"],
    ["queued", () => h("span.cell-queued", {}, "…"), "Queued"],
];

const KERNELS = [
    [() => store.running.length > 0, "busy", "Busy"],
    [(kernel) => kernel.running, "on", "Ready"],
    [always, "off", "Idle"],
];

const SUMMARY = [
    [(cells) => cells.length, (n) => `${n} cell${n === 1 ? "" : "s"}`, always],
    [(cells) => cells.filter((cell) => cell.execution_count != null).length, (n) => `${n} ran`, (n) => n > 0],
    [(cells) => cells.filter((cell) => cell.metadata?.sera?.ok === false).length, (n) => `${n} failed`, (n) => n > 0],
];

const LANGUAGES = new Map([
    ["code", "python"],
    ["markdown", "markdown"],
]);

const VARIABLE_COLUMNS = [
    ["Name", (row) => row.name],
    ["Type", (row) => h("span.variable-type", {}, row.type)],
    ["Shape", (row) => row.shape ?? ""],
    ["Size", (row) => bytes(row.size ?? 0)],
    ["Value", (row) => row.preview],
    [
        "",
        (row) =>
            row.table &&
            h(
                "button.tool.variable-open",
                {
                    type: "button",
                    title: `Show ${row.name} in the data grid, it stays linked to the notebook`,
                    onclick: () => openFrame(row.name).catch((error) => toasts.error(error)),
                },
                icon("table"),
                "Open",
            ),
    ],
];

const openFrame = (name) => reveal(name);

const signed = (value) => `${value < 0 ? "−" : "+"}${bytes(Math.abs(value))}`;

const FACTS = [
    [(sera) => sera.ok === false, () => "Failed", "The last run raised an error", "bad"],
    [(sera) => sera.ok === true, () => "Done", "The last run finished", "ok"],
    [(sera) => sera.elapsed !== undefined, (sera) => `${(sera.elapsed * 1000).toFixed(0)} ms`, "Run time", "time"],
    [
        (sera) => Boolean(sera.memory),
        (sera) => `${signed(sera.memory.delta)} · ${bytes(sera.memory.resident)}`,
        "Memory change · kernel memory",
        "memory",
    ],
];

function grow(area) {
    area.style.height = "auto";
    area.style.height = `${area.scrollHeight}px`;
}

export class NotebookView extends View {
    constructor(root) {
        super(root, [
            "notebook",
            "cell",
            "picked",
            "running",
            "queued",
            "editing",
            "variables",
            "inspecting",
            "presence",
            "sharing",
            "board",
            "drifted",
        ]);
    }

    render() {
        const notebook = store.notebook;
        if (!notebook) return this.fill(this.empty());
        const active = document.activeElement;
        const focused = active?.closest?.(".notebook-cell")?.dataset.index;
        const caret = active instanceof HTMLTextAreaElement && [active.selectionStart, active.selectionEnd];
        const outdated = stale(notebook.notebook.cells);
        this.fill(
            h("div.notebook-top", {}, this.header(notebook), steps.strip(), store.inspecting && this.variables()),
            this.page(notebook, outdated),
        );
        const target = store.focus ?? (focused === undefined ? null : Number(focused));
        const kept = store.focus === null && caret;
        store.focus = null;
        const area =
            target === null ? null : this.root.querySelector(`.notebook-cell[data-index="${target}"] textarea`);
        area?.focus();
        area && kept && area.setSelectionRange(...kept);
    }

    empty() {
        return h(
            "div.notebook-empty",
            {},
            h("span.notebook-badge.large", {}, icon("code")),
            h("h2", {}, "No notebook open"),
            h("p", {}, "Open a Jupyter notebook or start a new one. Cells run in your own Python."),
            h(
                "div.notebook-empty-actions",
                {},
                h(
                    "button.tool.primary",
                    { type: "button", onclick: () => commands.run("file.notebook") },
                    icon("plus"),
                    "New notebook",
                ),
                h("button.tool", { type: "button", onclick: () => commands.run("file.open") }, icon("folder"), "Open…"),
            ),
        );
    }

    page(notebook, outdated) {
        return h(
            "div.notebook",
            {},
            h(
                "ol.notebook-cells",
                { role: "list", "aria-label": "Cells" },
                notebook.notebook.cells.map((cell, index) => this.cell(cell, index, outdated.get(index))),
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
        );
    }

    header(notebook) {
        const kernel = notebook.kernel ?? {};
        const [, state, label] = KERNELS.find(([on]) => on(kernel));
        const cells = notebook.notebook.cells;
        return h(
            "header.notebook-head",
            {},
            h(
                "div.notebook-title",
                {},
                h(
                    "div.notebook-names",
                    {},
                    h("strong.notebook-name", { title: notebook.path }, notebook.name),
                    h(
                        "span.notebook-summary",
                        {},
                        SUMMARY.map(([measure, text, shown]) => [measure(cells), text, shown])
                            .filter(([n, , shown]) => shown(n))
                            .map(([n, text]) => text(n))
                            .join(" · "),
                    ),
                ),
                h(
                    "button.notebook-kernel",
                    {
                        type: "button",
                        className: `notebook-kernel ${state}`,
                        title: "Choose the Python that runs this notebook",
                        onclick: () => commands.run("notebook.kernel"),
                    },
                    h("span.kernel-dot"),
                    h("span.kernel-state", {}, label),
                    h("span.kernel-python", {}, kernel.interpreter ?? "python"),
                ),
                this.sharing(),
            ),
            h(
                "div.notebook-tools",
                {},
                h(
                    "div.tool-group",
                    {},
                    h(
                        "button.tool.primary",
                        { type: "button", onclick: () => notebooks.runAll() },
                        icon("play"),
                        "Run all",
                    ),
                    h("button.tool", { type: "button", onclick: () => notebooks.runSelected() }, "Run selected"),
                ),
                h(
                    "div.tool-group",
                    {},
                    h(
                        "button.tool",
                        {
                            type: "button",
                            disabled: !store.running.length,
                            onclick: () => notebooks.interrupt().catch((error) => toasts.error(error)),
                        },
                        icon("stop"),
                        "Interrupt",
                    ),
                    h("button.tool", { type: "button", onclick: () => notebooks.restart() }, icon("reset"), "Restart"),
                ),
                h(
                    "div.tool-group",
                    {},
                    h(
                        "label.notebook-rerun",
                        { title: "Run the cells that read what a cell changes, right after it" },
                        h("input", {
                            type: "checkbox",
                            checked: notebooks.rerun,
                            onchange: () => notebooks.toggleRerun(),
                        }),
                        "Re-run dependents",
                    ),
                    bridge.links.length > 0 &&
                        h(
                            "label.notebook-rerun.notebook-follow",
                            { title: "Run the linked cells again when their data changes in the app" },
                            h("input", {
                                type: "checkbox",
                                checked: follower.following,
                                onchange: () => follower.toggle(),
                            }),
                            "Follow the app",
                        ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            "aria-pressed": String(store.inspecting),
                            onclick: () => notebooks.toggleVariables().catch((error) => toasts.error(error)),
                        },
                        icon("table"),
                        "Variables",
                    ),
                ),
                h(
                    "div.tool-group",
                    {},
                    h(
                        "button.tool.notebook-generate",
                        {
                            type: "button",
                            title: "Add the open dataset's steps as cells you can regenerate",
                            disabled: notebooks.readonly,
                            onclick: () => commands.run("notebook.generate"),
                        },
                        icon("code"),
                        "From the app",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "Send an open dataset to this notebook as a variable",
                            onclick: () => commands.run("notebook.data"),
                        },
                        icon("table"),
                        "Add data",
                    ),
                    h(
                        "button.tool",
                        { type: "button", onclick: () => commands.run("notebook.charts") },
                        icon("chart"),
                        "Charts",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "Compare earlier runs or go back to one",
                            onclick: () => commands.run("notebook.history"),
                        },
                        icon("history"),
                        "History",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "See what uses memory and catch leaks",
                            onclick: () => commands.run("notebook.memory"),
                        },
                        icon("memory"),
                        "Memory",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "See the notebook as a graph of its data operations",
                            onclick: () => commands.run("notebook.flow"),
                        },
                        icon("pulse"),
                        "Pipeline",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "Turn the notebook into a web page or a PDF",
                            onclick: () => commands.run("notebook.report"),
                        },
                        icon("download"),
                        "Report",
                    ),
                ),
            ),
        );
    }

    sharing() {
        if (store.live.mode === "guest") return h("span.notebook-share.guest", {}, `In ${store.live.host}'s session`);
        const [state, label, title] = SHARING.get(notebooks.shared);
        return h(
            "button.notebook-share",
            {
                type: "button",
                className: `notebook-share ${state}`,
                title,
                onclick: () => commands.run("notebook.share"),
            },
            icon(notebooks.shared ? "link" : "eye-off"),
            label,
        );
    }

    people(index) {
        const here = store.presence.filter((person) => person.cell === index);
        return here.length
            ? h(
                  "div.cell-people",
                  {},
                  here.map((person) =>
                      h(
                          "span.cell-person",
                          { dataset: { tone: String(person.id % TONES) }, title: `${person.name} is on this cell` },
                          person.name,
                      ),
                  ),
              )
            : null;
    }

    cell(cell, index, outdated = []) {
        const selected = store.cell === index;
        const picked = store.picked.includes(index);
        const running = store.running.includes(index);
        const code = cell.cell_type === "code";
        const editing = code || store.editing === index || !notebooks.source(cell).trim();
        const state = code && STATES.find(([key]) => store[key].includes(index));
        const failed = code && !state && cell.metadata?.sera?.ok === false;
        const flags = [
            [selected, "selected"],
            [picked, "picked"],
            [state, state?.[0]],
            [failed, "failed"],
            [outdated.length, "stale"],
            [editing, "editing"],
        ];
        return h(
            "li.notebook-cell",
            {
                className: [
                    "notebook-cell",
                    cell.cell_type,
                    ...flags.filter(([on]) => on).map(([, name]) => name),
                ].join(" "),
                dataset: { index: String(index) },
                "aria-current": selected ? "true" : null,
                onclick: (event) => notebooks.select(index, event.shiftKey || event.ctrlKey || event.metaKey),
            },
            h(
                "div.cell-gutter",
                { "aria-label": state ? state[2] : `Execution ${cell.execution_count ?? "none"}` },
                code ? (state ? state[1]() : `[${cell.execution_count ?? " "}]`) : "",
            ),
            h(
                "div.cell-main",
                {},
                this.people(index),
                generator.banner(cell, index),
                banner(cell, index),
                editing ? this.editor(cell, index) : this.preview(cell, index),
                code && this.outputs(cell, index),
                code && this.facts(cell, outdated),
                h(
                    "div.cell-tools",
                    {},
                    ...CELL_TOOLS.filter(([, , , shown]) => shown(running, cell)).map(([glyph, title, run]) =>
                        tool(glyph, title, () => run(index)),
                    ),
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
                                kind === "code" ? "Python" : "Markdown",
                            ),
                        ),
                    ),
                ),
            ),
        );
    }

    editor(cell, index) {
        const area = h("textarea.cell-source", {
            readOnly: notebooks.readonly,
            spellcheck: false,
            rows: 1,
            "aria-label": `Cell ${index + 1} source`,
            value: notebooks.source(cell),
            oninput: () => {
                notebooks.edit(index, area.value);
                grow(area);
            },
            onfocus: () => store.cell === index || setTimeout(() => store.set({ cell: index, picked: [] })),
            onkeydown: (event) => this.key(event, area, index),
        });
        area.value = notebooks.source(cell);
        const paint = painted(area, LANGUAGES.get(cell.cell_type));
        requestAnimationFrame(() => grow(area));
        return h("div.code-field.cell-field", {}, paint, area);
    }

    preview(cell, index) {
        const node = h("div.cell-markdown.markdown", {
            translate: "no",
            tabindex: "0",
            title: "Double-click to edit",
            ondblclick: () => store.set({ editing: index, cell: index }),
            onkeydown: (event) => event.key === "Enter" && store.set({ editing: index, cell: index }),
        });
        node.innerHTML = markdown(notebooks.source(cell));
        return node;
    }

    outputs(cell, index) {
        const missing = [...new Set((cell.outputs ?? []).map((output) => notebooks.missing(output)).filter(Boolean))];
        return h(
            "div.cell-outputs",
            { "aria-live": "polite" },
            ...(cell.outputs ?? []).map((output, at) => this.output(output, index, at)).filter(Boolean),
            ...missing.map((name) =>
                h(
                    "button.tool.cell-install",
                    {
                        type: "button",
                        onclick: () => notebooks.install([name]).catch((error) => toasts.error(error)),
                    },
                    icon("download"),
                    `Install ${name}`,
                ),
            ),
        );
    }

    output(output, index, at) {
        const node = render(output);
        if (!node || !chart(output)) return node;
        return h(
            "div.output-chart",
            {},
            node,
            h(
                "button.tool.output-open",
                {
                    type: "button",
                    title: "Open in the charts panel to view it large or save it",
                    onclick: (event) => {
                        event.stopPropagation();
                        actions.figures.open(index, at);
                    },
                },
                icon("chart"),
                "Open",
            ),
        );
    }

    variables() {
        const rows = store.variables;
        return h(
            "aside.notebook-variables",
            { "aria-label": "Variables" },
            h("h3.variables-title", {}, "Variables", h("span", {}, String(rows.length))),
            rows.length
                ? h(
                      "table.variables-table",
                      {},
                      h(
                          "thead",
                          {},
                          h(
                              "tr",
                              {},
                              VARIABLE_COLUMNS.map(([title]) => h("th", { scope: "col" }, title)),
                          ),
                      ),
                      h(
                          "tbody",
                          {},
                          rows.map((row) =>
                              h(
                                  "tr",
                                  { title: row.preview },
                                  VARIABLE_COLUMNS.map(([, value]) => h("td", {}, value(row))),
                              ),
                          ),
                      ),
                  )
                : h("p.variables-empty", {}, "Run a cell to see the variables it creates."),
        );
    }

    facts(cell, outdated) {
        const sera = cell.metadata?.sera ?? {};
        return h(
            "div.cell-facts",
            {},
            outdated.length > 0 &&
                h(
                    "span.cell-stale",
                    { title: "Another cell changed these variables after this cell ran" },
                    icon("alert"),
                    `Stale: ${outdated.join(", ")}`,
                ),
            ...FACTS.filter(([shown]) => shown(sera)).map(([, label, title, kind]) =>
                h(`span.cell-fact.${kind}`, { title }, label(sera)),
            ),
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
            area.repaint();
            notebooks.edit(index, area.value);
        } else if (event.key === "Escape") {
            area.blur();
            store.set({ editing: null });
        }
    }
}
