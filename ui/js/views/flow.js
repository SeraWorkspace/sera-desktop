import { call, dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { framed } from "../engine/frames.js";
import { Board } from "../flow/board.js";
import { Graph } from "../flow/graph.js";
import { Inspector } from "../flow/inspector.js";
import { preferences } from "../layout/preferences.js";
import { menu, MenuEntry } from "./menu.js";
import { toasts } from "./toast.js";

const POLL = 150;
const HISTORY = 50;
const PLAN = 600;
const FRESH = -1;
const SHOWN = 12;
const CHART = { width: 440, height: 190 };
const SCALE = 2;
const UNTITLED = "untitled";
const DIRECTIONS = [
    ["LR", "arrow-right", "Left to right"],
    ["TB", "arrow-down", "Top to bottom"],
];
const DETAIL = new Map([
    ["steps", "Steps"],
    ["all", "Every operation"],
]);
const COLORS = new Map([
    ["kind", "Kind"],
    ["time", "Time"],
    ["memory", "Memory"],
    ["anomaly", "Anomalies"],
]);
const TABS = ["Debugger", "Time and memory", "Output"];
const VIEW = { direction: "LR", detail: "steps", color: "kind", minimap: true, editor: true, memory: true };
const RUNTIME = ["calls", "elapsed", "peak", "output", "error", "cached", "via", "during"];
const EXAMPLE = `import pandas as pd

# %% Keep the online channel
df = df[df["channel"] == "Online"].copy()
df["price"] = df["revenue"] / df["units"]

# %% Growth month over month
df["growth"] = df.groupby("region")["revenue"].pct_change()

def best_months(frame):
    cut = frame["revenue"].median()
    return frame[frame["revenue"] > cut]

# %% Totals by region
best = best_months(df)
totals = best.groupby("region", as_index=False)["revenue"].sum().sort_values("revenue")
print(totals)
`;

const skeleton = (nodes) =>
    nodes.map((node) => Object.fromEntries(Object.entries(node).filter(([key]) => !RUNTIME.includes(key))));

const select = (label, options, value, change) =>
    h(
        "label.flow-pick",
        {},
        h("span", {}, label),
        h(
            "select",
            { onchange: (e) => change(e.target.value), "aria-label": label },
            [...options].map(([id, title]) => h("option", { value: id, selected: id === value }, title)),
        ),
    );

export class FlowDialog {
    #found = { plan: {}, nodes: [], kinds: [], findings: [] };
    #graph = null;
    #layout = null;
    #shape = "";
    #picked = null;
    #state = {};
    #ticket = null;
    #busy = false;
    #halted = false;
    #timer = null;
    #file = UNTITLED;
    #last = [];
    #run = null;
    #folder = null;
    #undo = [];
    #redo = [];

    constructor(root) {
        this.root = root;
        this.view = { ...VIEW, ...preferences.get("flow.view", {}) };
        this.code = h("textarea.flow-code", {
            spellcheck: false,
            "aria-label": "Python pipeline",
            onkeydown: (e) => this.key(e),
            oninput: () => this.edited(),
        });
        this.interpreter = h("input.python-interpreter", { "aria-label": "Python interpreter", placeholder: "python" });
        this.memory = h("input", {
            type: "checkbox",
            checked: this.view.memory,
            onchange: () => this.setting("memory", this.memory.checked),
        });
        this.board = new Board({
            pick: (id) => this.pick(id),
            moved: (positions) => this.moved(positions),
            open: (id) => this.source(id),
            menu: (event, target) => this.menu(event, target),
            fold: (key) => this.fold(key),
            rename: (key, name) => this.name(key, name),
            breakpoint: (id) => this.breakpoint(id),
            zoomed: (k) => (this.zoomLabel.textContent = `${Math.round(k * 100)} %`),
        });
        this.inspector = new Inspector({
            pick: (id) => this.pick(id, true),
            run: (statement) => this.run(statement),
            breakpoint: (id) => this.breakpoint(id),
            note: (id, text) => this.remember("notes", id, text),
            label: (id, text) => this.remember("labels", id, text),
            fold: (key) => this.fold(key),
            control: (word) => this.control(word),
        });
        this.zoomLabel = h("span.flow-zoom", {}, "100 %");
        this.legend = h("span.flow-legend");
        this.editor = h(
            "div.flow-editor",
            {},
            this.code,
            h("button.link", { type: "button", onclick: () => this.load() }, icon("folder"), "Open a .py file…"),
        );
        this.findings = h("div.flow-findings");
        this.charts = h("div.flow-charts");
        this.output = h("div.flow-output");
        this.panels = [this.findings, this.charts, this.output];
        this.tabs = h(
            "div.flow-tabs",
            { role: "tablist" },
            TABS.map((title, at) =>
                h("button.chip", { type: "button", role: "tab", onclick: () => this.tab(at) }, title),
            ),
        );
        this.status = h("span.python-status", { role: "status" });
        this.button = h("button.tool.primary", { type: "button", onclick: () => this.run(FRESH) }, icon("play"), "Run");
        this.stop = h(
            "button.tool",
            { type: "button", hidden: true, onclick: () => this.control("stop") },
            icon("stop"),
            "Stop",
        );
        this.file = h("span.flow-file");
        this.toolbar = h("div.flow-toolbar", { role: "toolbar", "aria-label": "Graph" });
        this.dialog = h(
            "div.dialog.flow",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Pipeline visualizer",
                onkeydown: (e) => this.shortcut(e),
            },
            h(
                "div.flow-head",
                {},
                h("h2.dialog-title", {}, "Pipeline visualizer"),
                this.file,
                h(
                    "p.dialog-text",
                    {},
                    "Every pandas, Polars, NumPy or own-function operation of the script becomes a block, linked by the data it passes on. ",
                    h("code", {}, "# %% Title"),
                    " or a comment above a statement starts a named group.",
                ),
            ),
            h(
                "div.flow-body",
                { className: `flow-body${this.view.editor ? "" : " no-editor"}` },
                this.editor,
                h("div.flow-main", {}, this.toolbar, h("div.flow-canvas", {}, this.board.root, this.legend)),
                this.inspector.root,
            ),
            h("div.flow-bottom", {}, this.tabs, ...this.panels),
            h(
                "div.dialog-actions",
                {},
                h("label.python-field", {}, "Interpreter", this.interpreter),
                h(
                    "label.flow-check",
                    { title: "Measure the memory of every operation, slower" },
                    this.memory,
                    "Memory",
                ),
                this.status,
                h(
                    "button.tool",
                    {
                        type: "button",
                        title: "Forget the kept results of every statement",
                        onclick: () => this.fresh(),
                    },
                    "Run fresh",
                ),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.stop,
                this.button,
            ),
        );
        this.root.append(this.dialog);
        new ResizeObserver(() => this.#layout && this.board.fit()).observe(this.board.root);
        this.tools();
        this.tab(0);
    }

    get saved() {
        return preferences.get("flow.files", {})[this.#file] ?? {};
    }

    keep(change, undoable = false) {
        const files = preferences.get("flow.files", {});
        const entry = files[this.#file] ?? {};
        if (undoable) {
            this.#undo.push(structuredClone(entry));
            this.#undo.length > HISTORY && this.#undo.shift();
            this.#redo = [];
        }
        change(entry);
        files[this.#file] = entry;
        preferences.set("flow.files", files);
    }

    setting(key, value) {
        this.view[key] = value;
        preferences.set("flow.view", this.view);
    }

    tools() {
        const toggle = (key, glyph, title) =>
            h(
                "button.chip",
                {
                    type: "button",
                    title,
                    "aria-pressed": String(Boolean(this.view[key])),
                    onclick: () => {
                        this.setting(key, !this.view[key]);
                        this.tools();
                        this.apply();
                    },
                },
                icon(glyph),
            );
        this.toolbar.replaceChildren(
            toggle("editor", "code", "Show the script"),
            h(
                "div.flow-seg",
                { role: "group", "aria-label": "Direction" },
                DIRECTIONS.map(([id, glyph, title]) =>
                    h(
                        "button.chip",
                        {
                            type: "button",
                            title,
                            "aria-pressed": String(this.view.direction === id),
                            onclick: () => this.change("direction", id),
                        },
                        icon(glyph),
                    ),
                ),
            ),
            select("Show", DETAIL, this.view.detail, (value) => this.change("detail", value)),
            select("Color", COLORS, this.view.color, (value) => this.change("color", value)),
            h("span.flow-gap"),
            h(
                "button.chip",
                { type: "button", title: "Zoom out", onclick: () => this.board.zoomOut() },
                icon("zoom-out"),
            ),
            this.zoomLabel,
            h("button.chip", { type: "button", title: "Zoom in", onclick: () => this.board.zoomIn() }, icon("zoom-in")),
            h(
                "button.chip",
                { type: "button", title: "Fit the graph", onclick: () => this.board.fit() },
                icon("search"),
            ),
            toggle("minimap", "grid", "Overview"),
            h(
                "button.chip",
                { type: "button", title: "Forget the blocks you moved", onclick: () => this.reset() },
                icon("reset"),
            ),
            h(
                "button.chip",
                { type: "button", title: "Save the graph as SVG", onclick: () => this.save("svg") },
                icon("download"),
                "SVG",
            ),
            h(
                "button.chip",
                { type: "button", title: "Save the graph as PNG", onclick: () => this.save("png") },
                icon("image"),
                "PNG",
            ),
        );
    }

    apply() {
        this.dialog.querySelector(".flow-body").classList.toggle("no-editor", !this.view.editor);
        this.board.minimap = this.view.minimap;
        this.draw();
    }

    change(key, value) {
        this.setting(key, value);
        this.tools();
        this.#shape = "";
        this.draw(true);
    }

    async open(code, options = {}) {
        const { interpreter } = await call("python.setup");
        this.interpreter.value = interpreter;
        this.#file = options.key ?? options.path ?? UNTITLED;
        this.#folder = options.folder ?? null;
        this.file.textContent = options.name ?? "";
        this.code.value = code ?? preferences.get("flow", EXAMPLE);
        this.#found = { plan: {}, nodes: [], kinds: [], findings: [] };
        this.#last = [];
        this.#picked = null;
        this.root.hidden = false;
        this.apply();
        await this.plan();
        this.board.fit();
        this.code.focus();
    }

    close() {
        this.#busy && this.control("stop");
        this.root.hidden = true;
    }

    tab(at) {
        [...this.tabs.children].forEach((button, index) => {
            button.classList.toggle("on", index === at);
            button.setAttribute("aria-selected", String(index === at));
        });
        this.panels.forEach((panel, index) => (panel.hidden = index !== at));
    }

    key(event) {
        if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            this.run(FRESH);
        } else if (event.key === "Tab") {
            event.preventDefault();
            this.code.setRangeText("    ", this.code.selectionStart, this.code.selectionEnd, "end");
        }
    }

    shortcut(event) {
        const paused = this.#state.paused;
        const keys = {
            Escape: () => this.close(),
            F8: () => paused && this.control("continue"),
            F10: () => paused && this.control("step"),
            F9: () => this.#picked && this.breakpoint(this.#picked),
            z: () => this.history(event.shiftKey ? "redo" : "undo"),
            y: () => this.history("redo"),
        };
        const typing = event.target.closest("input, select, textarea");
        const mod = event.ctrlKey || event.metaKey;
        if (!keys[event.key] || (typing && ["Escape", "z", "y"].includes(event.key))) return;
        if (["z", "y"].includes(event.key) && !mod) return;
        event.preventDefault();
        keys[event.key]();
    }

    async load() {
        const path = await dialog().open({ multiple: false, filters: [{ name: "Python", extensions: ["py"] }] });
        if (!path) return;
        const { code, name } = await call("flow.open", { path });
        this.#file = path;
        this.file.textContent = name ?? "";
        this.code.value = code;
        this.#found = { plan: {}, nodes: [], kinds: [], findings: [] };
        this.#last = [];
        await this.plan();
        this.board.fit();
    }

    edited() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.plan(), PLAN);
    }

    async plan() {
        const code = this.code.value;
        const found = await call("flow.plan", { code, interpreter: this.interpreter.value }).catch((error) => ({
            error: { message: String(error?.message ?? error) },
        }));
        if (this.#busy || code !== this.code.value) return;
        if (found.error) {
            this.status.textContent = found.error.line
                ? `Line ${found.error.line}: ${found.error.message}`
                : found.error.message;
            return;
        }
        this.status.textContent = "";
        const { kinds, ...plan } = found;
        this.#found = { plan, kinds, nodes: [], findings: [] };
        this.#last = [];
        this.draw();
    }

    look() {
        const saved = this.saved;
        return {
            direction: this.view.direction,
            color: this.view.color,
            picked: this.#picked,
            running: this.#state.running ?? null,
            paused: this.#state.paused?.paused ?? null,
            breaks: new Set(saved.breaks ?? []),
            notes: saved.notes ?? {},
            labels: saved.labels ?? {},
            collapsed: saved.collapsed ?? [],
        };
    }

    draw(relayout = false) {
        const saved = this.saved;
        const graph = new Graph(this.#found, {
            detail: this.view.detail,
            collapsed: saved.collapsed ?? [],
            names: saved.names ?? {},
            positions: saved.positions?.[this.view.direction] ?? {},
        });
        const shape = `${this.view.direction}|${graph.nodes.map((node) => node.id).join(",")}|${graph.edges.length}`;
        const fresh = relayout || shape !== this.#shape || !this.#layout;
        this.#graph = graph;
        if (fresh) this.#layout = graph.layout(this.view.direction);
        const first = !this.#shape;
        this.#shape = shape;
        fresh ? this.board.draw(graph, this.#layout, this.look()) : this.board.update(graph, this.look());
        first && this.board.fit();
        this.legend.dataset.color = this.view.color;
        this.legend.replaceChildren(...this.swatches(graph));
        this.inspector.show(graph, this.#picked, { ...this.look(), paused: this.#state.paused });
        this.debug();
        const lost = document.activeElement === document.body || !document.activeElement?.isConnected;
        !this.root.hidden && lost && this.board.root.focus({ preventScroll: true });
    }

    swatches(graph) {
        if (this.view.color === "kind") {
            const used = [...new Set(graph.nodes.map((node) => node.kind))].map((id) => graph.kind({ kind: id }));
            return used
                .slice(0, 8)
                .map((kind) =>
                    h("span.flow-swatch", { className: `flow-swatch kind-${kind.id}` }, icon(kind.icon), kind.label),
                );
        }
        const ends = { time: ["fast", "slow"], memory: ["light", "heavy"], anomaly: ["clean", "suspect"] }[
            this.view.color
        ];
        return [h("span", {}, ends[0]), h("i.flow-ramp"), h("span", {}, ends[1])];
    }

    pick(id, center = false) {
        this.#picked = id;
        center && id && this.board.select([id]);
        this.draw();
        center && id && this.board.reveal(id);
    }

    history(way) {
        const [from, to] = way === "undo" ? [this.#undo, this.#redo] : [this.#redo, this.#undo];
        const entry = from.pop();
        if (!entry) return toasts.show(way === "undo" ? "Nothing to undo" : "Nothing to redo");
        const files = preferences.get("flow.files", {});
        to.push(structuredClone(files[this.#file] ?? {}));
        files[this.#file] = entry;
        preferences.set("flow.files", files);
        this.draw(true);
    }

    source(id) {
        this.reveal(id);
        const node = this.#graph?.byId.get(id) ?? this.#graph?.nodes.find((n) => n.id === id);
        if (!node?.line || (node.file && node.file !== "script.py")) return;
        if (!this.view.editor) {
            this.setting("editor", true);
            this.tools();
            this.apply();
        }
        const lines = this.code.value.split("\n");
        const start = lines.slice(0, node.line - 1).reduce((sum, line) => sum + line.length + 1, 0);
        const end = lines.slice(0, node.end ?? node.line).reduce((sum, line) => sum + line.length + 1, 0) - 1;
        this.code.focus();
        this.code.setSelectionRange(start, Math.max(start, end));
        const height = parseFloat(getComputedStyle(this.code).lineHeight) || 18;
        this.code.scrollTop = Math.max(0, (node.line - 3) * height);
    }

    menu(event, target) {
        const graph = this.#graph;
        if (target.edge) {
            const name = (id) =>
                this.saved.labels?.[id] ||
                graph.byId.get(id)?.label ||
                graph.nodes.find((n) => n.id === id)?.label ||
                id;
            return menu.open(event, [
                new MenuEntry(`Go to ${name(target.edge.from)}`, () => this.pick(target.edge.from, true)),
                new MenuEntry(`Go to ${name(target.edge.to)}`, () => this.pick(target.edge.to, true)),
            ]);
        }
        if (target.node) {
            const id = target.node;
            const node = graph.nodes.find((n) => n.id === id);
            this.pick(id);
            const statement = node?.during ?? node?.statement;
            const group = node?.group ?? (node?.band !== "inputs" ? node?.band : null);
            const breaking = (this.saved.breaks ?? []).includes(id);
            const plain = node && node.role !== "source" && node.role !== "group";
            return menu.open(event, [
                new MenuEntry("Show the code", () => this.source(id), Boolean(node?.line)),
                new MenuEntry(breaking ? "Remove the pause" : "Pause before it", () => this.breakpoint(id), plain),
                new MenuEntry("Run from here", () => this.run(statement), Number.isInteger(statement) && !this.#busy),
                new MenuEntry("Rename…", () => this.focus(".flow-rename"), Boolean(node)),
                new MenuEntry("Add a note…", () => this.focus(".flow-note"), plain),
                node?.role === "group"
                    ? new MenuEntry("Expand", () => this.fold(id.slice("group:".length)))
                    : new MenuEntry("Collapse its group", () => this.fold(group), Boolean(group)),
                new MenuEntry("Show what feeds it", () => this.lineage(id)),
            ]);
        }
        menu.open(event, [
            new MenuEntry("Fit the graph", () => this.board.fit()),
            new MenuEntry("Show it all", () => this.board.whole()),
            new MenuEntry(this.view.direction === "LR" ? "Lay out top to bottom" : "Lay out left to right", () =>
                this.change("direction", this.view.direction === "LR" ? "TB" : "LR"),
            ),
            new MenuEntry("Forget the moved blocks", () => this.reset(), Boolean(this.saved.positions)),
            new MenuEntry("Undo", () => this.history("undo"), this.#undo.length > 0),
        ]);
    }

    focus(selector) {
        requestAnimationFrame(() => {
            const field = this.inspector.root.querySelector(selector);
            field?.focus();
            field?.select?.();
        });
    }

    lineage(id) {
        const ids = [id, ...this.#graph.upstream(id)];
        this.board.select(ids);
        toasts.show(`${ids.length - 1} operations feed this block`);
    }

    moved(positions) {
        this.keep((entry) => {
            entry.positions ??= {};
            entry.positions[this.view.direction] = { ...(entry.positions[this.view.direction] ?? {}), ...positions };
        }, true);
        this.draw(true);
    }

    reset() {
        this.keep((entry) => delete entry.positions, true);
        this.draw(true);
        this.board.fit();
    }

    fold(key) {
        this.keep((entry) => {
            const collapsed = new Set(entry.collapsed ?? []);
            collapsed.has(key) ? collapsed.delete(key) : collapsed.add(key);
            entry.collapsed = [...collapsed];
        }, true);
        if (this.#picked?.startsWith("group:")) this.#picked = null;
        this.draw(true);
    }

    name(key, title) {
        this.keep((entry) => {
            entry.names = { ...(entry.names ?? {}) };
            title ? (entry.names[key] = title) : delete entry.names[key];
        }, true);
        this.draw(true);
    }

    remember(field, id, text) {
        this.keep((entry) => {
            entry[field] = { ...(entry[field] ?? {}) };
            text ? (entry[field][id] = text) : delete entry[field][id];
        });
        this.draw();
    }

    breakpoint(id) {
        this.keep((entry) => {
            const breaks = new Set(entry.breaks ?? []);
            breaks.has(id) ? breaks.delete(id) : breaks.add(id);
            entry.breaks = [...breaks];
        });
        this.draw();
    }

    debug() {
        const groups = this.#found.findings ?? [];
        const label = (id) => this.saved.labels?.[id] || this.#graph?.byId.get(id)?.label || id;
        this.findings.replaceChildren(
            groups.length
                ? h(
                      "div.flow-groups",
                      {},
                      groups.map((group) =>
                          h(
                              "section.flow-group",
                              { className: `flow-group ${group.probe}` },
                              h("h4", {}, group.title, h("em", {}, String(group.items.length))),
                              h(
                                  "ul",
                                  {},
                                  group.items.map((item) =>
                                      h(
                                          "li",
                                          {},
                                          h(
                                              "button.link",
                                              { type: "button", onclick: () => this.reveal(item.node) },
                                              label(item.node),
                                          ),
                                          h("span", {}, item.text),
                                      ),
                                  ),
                              ),
                          ),
                      ),
                  )
                : h(
                      "p.empty",
                      {},
                      this.#found.nodes?.length
                          ? "Nothing unusual: no rows lost, no new missing, infinite or duplicate values."
                          : "Run the script to watch its data.",
                  ),
        );
    }

    reveal(id) {
        const graph = this.#graph;
        const node = graph?.byId.get(id);
        if (!node) return this.pick(id, true);
        const folded = graph.folded(node);
        if (folded) {
            this.fold(folded);
            return this.reveal(id);
        }
        if (graph.hidden(node) && this.view.detail !== "all") this.change("detail", "all");
        this.pick(id, true);
    }

    async chart(family, title, labels, values) {
        const html = await engine.render(family, { title, labels, values, ...CHART });
        return h("figure.flow-chart", {}, framed(title, html));
    }

    async plot() {
        const graph = this.#graph;
        const ran = graph.all.filter(
            (node) => node.calls && !node.cached && node.role !== "function" && node.role !== "source",
        );
        if (!ran.length) {
            this.charts.replaceChildren(h("p.empty", {}, "Every statement was reused, nothing was timed."));
            return;
        }
        const name = (node) => (this.saved.labels?.[node.id] || node.label || node.id).slice(0, 18);
        const top = (measure) => [...ran].sort((a, b) => measure(b) - measure(a)).slice(0, SHOWN);
        const slow = top((node) => node.elapsed ?? 0);
        const heavy = top((node) => node.peak ?? 0).filter((node) => node.peak);
        const tables = graph.all.filter((node) => node.table && !["column", "operator"].includes(node.role));
        const figures = await Promise.all(
            [
                this.chart(
                    "bar",
                    "Slowest operations (ms)",
                    slow.map(name),
                    slow.map((node) => Number(((node.elapsed ?? 0) * 1000).toFixed(2))),
                ),
                heavy.length &&
                    this.chart(
                        "bar",
                        "Peak memory (KiB)",
                        heavy.map(name),
                        heavy.map((node) => Number(((node.peak ?? 0) / 1024).toFixed(1))),
                    ),
                tables.length > 1 &&
                    this.chart(
                        "area",
                        "Rows along the pipeline",
                        tables.map(name),
                        tables.map((node) => node.table.rows),
                    ),
            ].filter(Boolean),
        ).catch((error) => [h("p.empty", {}, String(error?.message ?? error))]);
        this.charts.replaceChildren(...figures);
    }

    report() {
        const run = this.#run;
        if (!run) return;
        this.output.replaceChildren(
            run.stdout ? h("pre.flow-log", {}, run.stdout) : h("p.empty", {}, "The script printed nothing."),
            run.stderr && h("pre.flow-log.err", {}, run.stderr),
            ...(run.charts ?? []).map((chart) => h("figure.flow-chart", {}, framed(chart.title, chart.html))),
        );
    }

    progress(found) {
        if (!found?.plan) return;
        const live = new Map(found.nodes.map((node) => [node.node, node]));
        const base = this.#last;
        const known = new Set(base.map((node) => node.node ?? node.id));
        const nodes = [
            ...base.map((node) => live.get(node.node ?? node.id) ?? node),
            ...found.nodes.filter((node) => !known.has(node.node)),
        ];
        this.#state = found.state ?? {};
        this.#found = { ...this.#found, plan: found.plan, nodes, findings: [] };
        this.draw();
        const paused = this.#state.paused;
        if (paused && this.#picked !== paused.paused) {
            this.pick(paused.paused, true);
            this.status.textContent = "Paused, F8 continues, F10 steps";
            toasts.show("Paused before an operation");
        }
    }

    async watch(ticket) {
        while (this.#busy && this.#ticket === ticket) {
            await new Promise((resolve) => setTimeout(resolve, POLL));
            const found = await call("flow.progress", { ticket }).catch(() => null);
            this.#busy && this.#ticket === ticket && this.progress(found);
        }
    }

    async control(word) {
        if (!this.#ticket) return;
        await call("flow.control", { ticket: this.#ticket, action: word }).catch((error) => toasts.error(error));
        this.#halted = word === "stop";
        if (word !== "stop") {
            this.#state = { ...this.#state, paused: null };
            this.status.textContent = "Running…";
            this.draw();
        }
    }

    target() {
        if (this.#folder) return { folder: this.#folder };
        return store.active === null ? null : { id: store.active };
    }

    async fresh() {
        const target = this.target();
        if (!target) return toasts.error("Open a file first");
        const { removed } = await call("flow.forget", target);
        toasts.show(removed ? `Forgot ${removed} kept statement${removed === 1 ? "" : "s"}` : "Nothing was kept");
        await this.run(FRESH);
    }

    async run(from) {
        const target = this.target();
        if (!target) return toasts.error("Open a file first");
        if (this.#busy) return;
        preferences.set("flow", this.code.value);
        const ticket = `flow-${Date.now()}`;
        this.#ticket = ticket;
        this.#busy = true;
        this.#halted = false;
        this.#state = {};
        if (!this.#last.length) this.#last = skeleton(this.#found.nodes?.length ? this.#found.nodes : this.planned());
        this.#found = { ...this.#found, nodes: this.#last, findings: [] };
        const focused = this.dialog.contains(document.activeElement) && document.activeElement !== this.code;
        this.button.disabled = true;
        this.stop.hidden = false;
        (focused || document.activeElement === document.body) && this.board.root.focus({ preventScroll: true });
        this.status.textContent = "Running…";
        this.draw();
        this.watch(ticket);
        try {
            const found = await call("flow.run", {
                ...target,
                code: this.code.value,
                interpreter: this.interpreter.value,
                ticket,
                from: Number.isInteger(from) ? from : FRESH,
                breaks: this.saved.breaks ?? [],
                memory: this.view.memory,
            });
            this.#busy = false;
            this.#state = {};
            this.#run = found.run;
            this.#found = found;
            this.#last = skeleton(found.nodes);
            this.draw();
            this.outcome(found);
            this.report();
            await this.plot();
        } catch (error) {
            this.status.textContent = String(error?.message ?? error);
        } finally {
            this.#busy = false;
            this.#ticket = null;
            this.#state = {};
            this.button.disabled = false;
            this.stop.hidden = true;
        }
    }

    planned() {
        return new Graph({ plan: this.#found.plan, kinds: this.#found.kinds }, { detail: "all" }).all.map((node) => ({
            ...node,
            node: node.id,
        }));
    }

    outcome(found) {
        const { run, statements, nodes } = found;
        const kept = statements.filter((statement) => statement.cached).length;
        const failed = statements.find((statement) => statement.ok === false);
        const broken = nodes.find((node) => node.error);
        const total = nodes.filter((node) => node.role !== "source").length;
        const outcome =
            found.state?.stopped || this.#halted
                ? "stopped"
                : run.stopped
                  ? "stopped, it ran too long"
                  : failed
                    ? `line ${failed.error?.line ?? "?"} failed: ${failed.error?.message ?? ""}`
                    : "done";
        this.status.textContent = [
            outcome,
            `${total} operations`,
            `${run.elapsed.toFixed(1)} s`,
            kept && `${kept} statements reused`,
        ]
            .filter(Boolean)
            .join(" · ");
        if (broken) return this.reveal(broken.node);
        this.tab(found.findings.length ? 0 : 1);
    }

    async save(format) {
        if (!this.#layout) return;
        const name = String(this.file.textContent || "pipeline").replace(/\.py$/, "");
        const path = await dialog().save({
            defaultPath: `${name}.${format}`,
            filters: [{ name: format.toUpperCase(), extensions: [format] }],
        });
        if (!path) return;
        try {
            const text = this.board.export();
            const saved =
                format === "svg"
                    ? await call("export.text", { path, text })
                    : await call("export.bytes", { path, base64: await this.raster(text) });
            toasts.show(`Saved ${saved.path} · ${bytes(saved.bytes)}`);
        } catch (error) {
            toasts.error(error);
        }
    }

    async raster(text) {
        const image = new Image();
        image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
        await image.decode();
        const canvas = document.createElement("canvas");
        canvas.width = image.naturalWidth * SCALE;
        canvas.height = image.naturalHeight * SCALE;
        const context = canvas.getContext("2d");
        context.scale(SCALE, SCALE);
        context.drawImage(image, 0, 0);
        return canvas.toDataURL("image/png").split(",")[1];
    }
}
