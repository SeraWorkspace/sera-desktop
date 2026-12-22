import { call, dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const SVG = "http://www.w3.org/2000/svg";
const POLL = 120;
const FRESH = -1;
const CHART = { width: 420, height: 160 };
const BEND = 40;
const FRAME_STYLE = "<style>html,body{margin:0;height:100%;overflow:hidden;background:#fff}</style>";
const GIVEN = new Set(["df", "rows", "table_path"]);
const EXAMPLE = `import pandas as pd

# Keep the online channel
df = df[df["channel"] == "Online"].copy()

# Revenue per unit
df["price"] = df["revenue"] / df["units"]

# Growth month over month
df["growth"] = df.groupby("region")["revenue"].pct_change()

# Best months
best = df[df["revenue"] > df["revenue"].median()]

# Totals by region
totals = best.groupby("region", as_index=False)["revenue"].sum()
print(totals)
`;

const svg = (tag, attributes = {}) => {
    const node = document.createElementNS(SVG, tag);
    Object.entries(attributes).forEach(([key, value]) => node.setAttribute(key, value));
    return node;
};

const route = (from, to) => {
    if (to.x > from.x) {
        const bend = Math.max(BEND, (to.x - from.x) / 2);
        return `M ${from.x} ${from.y} C ${from.x + bend} ${from.y}, ${to.x - bend} ${to.y}, ${to.x} ${to.y}`;
    }
    const middle = (from.y + to.y) / 2;
    return [
        `M ${from.x} ${from.y}`,
        `C ${from.x + BEND} ${from.y}, ${from.x + BEND} ${middle}, ${from.x} ${middle}`,
        `L ${to.x} ${middle}`,
        `C ${to.x - BEND} ${middle}, ${to.x - BEND} ${to.y}, ${to.x} ${to.y}`,
    ].join(" ");
};

const short = (type) =>
    String(type ?? "")
        .split(".")
        .pop();
const seconds = (value) => (value >= 1 ? `${value.toFixed(2)} s` : `${(value * 1000).toFixed(1)} ms`);

class Graph {
    constructor(plan) {
        this.blocks = plan.map((block, index) => ({ ...block, index }));
        const last = new Map([...GIVEN].map((name) => [name, "source"]));
        this.edges = [];
        this.blocks.forEach((block) => {
            block.reads
                .filter((name) => last.has(name))
                .forEach((name) => this.edges.push({ from: last.get(name), to: block.index, name }));
            block.writes.forEach((name) => last.set(name, block.index));
        });
        const depth = new Map([["source", 0]]);
        this.blocks.forEach((block) => {
            const before = this.edges.filter((e) => e.to === block.index).map((e) => depth.get(e.from) ?? 0);
            depth.set(block.index, block.role === "step" ? 1 + Math.max(0, ...before) : 0);
        });
        this.depth = depth;
    }

    layers() {
        const columns = new Map();
        [["source", 0], ...this.blocks.map((b) => [b.index, this.depth.get(b.index)])].forEach(([id, at]) => {
            columns.has(at) || columns.set(at, []);
            columns.get(at).push(id);
        });
        return [...columns.entries()].sort(([a], [b]) => a - b).map(([, ids]) => ids);
    }

    into(index) {
        return this.edges.filter((edge) => edge.to === index);
    }
}

export class FlowDialog {
    #graph = null;
    #steps = new Map();
    #given = [];
    #nodes = new Map();
    #picked = null;
    #running = null;
    #findings = [];
    #busy = false;

    constructor(root) {
        this.root = root;
        this.code = h("textarea.flow-code", {
            spellcheck: false,
            "aria-label": "Python pipeline",
            onkeydown: (e) => this.key(e),
            oninput: () => this.plan(),
        });
        this.interpreter = h("input.python-interpreter", { "aria-label": "Python interpreter", placeholder: "python" });
        this.wires = svg("svg", { class: "flow-wires" });
        this.layers = h("div.flow-layers");
        this.canvas = h("div.flow-canvas", {}, this.wires, this.layers);
        this.board = h("div.flow-board", {}, this.canvas);
        this.inspector = h("div.flow-inspector");
        this.charts = h("div.flow-charts");
        this.debugger = h("div.flow-findings");
        this.status = h("span.python-status");
        this.button = h("button.tool.primary", { type: "button", onclick: () => this.run(FRESH) }, icon("play"), "Run");
        this.tabs = h(
            "div.flow-tabs",
            { role: "tablist" },
            ["Debugger", "Time and memory"].map((title, at) =>
                h("button.chip", { type: "button", role: "tab", onclick: () => this.tab(at) }, title),
            ),
        );
        this.dialog = h(
            "div.dialog.flow",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Pipeline visualizer",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h(
                "div.flow-head",
                {},
                h("h2.dialog-title", {}, "Pipeline visualizer"),
                h(
                    "p.dialog-text",
                    {},
                    "Each top-level statement of the script is a block; a comment line above it names it. ",
                    "The script gets the table as ",
                    h("code", {}, "df"),
                    " and ",
                    h("code", {}, "rows"),
                    ".",
                ),
            ),
            h(
                "div.flow-body",
                {},
                h(
                    "div.flow-editor",
                    {},
                    this.code,
                    h(
                        "button.link",
                        { type: "button", onclick: () => this.load() },
                        icon("folder"),
                        "Open a .py file…",
                    ),
                ),
                this.board,
                this.inspector,
            ),
            h("div.flow-bottom", {}, this.tabs, this.debugger, this.charts),
            h(
                "div.dialog-actions",
                {},
                h("label.python-field", {}, "Interpreter", this.interpreter),
                this.status,
                h(
                    "button.tool",
                    {
                        type: "button",
                        title: "Forget the kept results of every step",
                        onclick: () => this.fresh(),
                    },
                    "Run fresh",
                ),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
        new ResizeObserver(() => this.#graph && this.fit()).observe(this.board);
        this.tab(0);
    }

    async open(code) {
        const { interpreter } = await call("python.setup");
        this.interpreter.value = interpreter;
        this.code.value = code ?? preferences.get("flow", EXAMPLE);
        this.root.hidden = false;
        this.plan();
        this.code.focus();
    }

    close() {
        this.root.hidden = true;
    }

    tab(at) {
        [...this.tabs.children].forEach((button, index) => button.classList.toggle("on", index === at));
        this.debugger.hidden = at !== 0;
        this.charts.hidden = at !== 1;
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

    async load() {
        const path = await dialog().open({ multiple: false, filters: [{ name: "Python", extensions: ["py"] }] });
        if (!path) return;
        const { code } = await call("flow.open", { path });
        this.code.value = code;
        this.plan();
    }

    plan(plan = null) {
        if (plan) return this.draw(plan);
        const blocks = this.code.value.split(/\n(?=\S)/).filter((part) => part.trim() && !part.trim().startsWith("#"));
        this.#steps.clear();
        this.#findings = [];
        this.draw(
            blocks.map((part) => ({
                title: part.split("\n")[0].slice(0, 60),
                role: "step",
                reads: [],
                writes: [],
            })),
        );
    }

    draw(plan) {
        this.#graph = new Graph(plan);
        this.#nodes.clear();
        this.layers.replaceChildren(
            ...this.#graph.layers().map((ids) =>
                h(
                    "div.flow-layer",
                    {},
                    ids.map((id) => this.node(id)),
                ),
            ),
        );
        requestAnimationFrame(() => this.fit());
        this.inspect(this.#picked);
        this.debug();
    }

    node(id) {
        const block = id === "source" ? null : this.#graph.blocks[id];
        const step = block ? this.#steps.get(id) : null;
        const outputs = block ? (step?.writes ?? block.writes.map((name) => ({ name }))) : this.sources();
        const inputs = block ? (step?.reads ?? block.reads.map((name) => ({ name }))) : [];
        const state = this.state(id, step);
        const flagged = this.#findings.some((group) => group.items.some((item) => item.step === id));
        const node = h(
            "button.flow-node",
            {
                type: "button",
                className: `flow-node ${block?.role ?? "source"} ${state}${this.#picked === id ? " picked" : ""}`,
                onclick: () => this.inspect(id),
                dataset: { node: String(id) },
            },
            h(
                "div.flow-node-head",
                {},
                h("span.flow-node-index", {}, block ? String(id + 1) : "in"),
                h("strong", {}, block ? block.title : (store.dataset?.name ?? "Table")),
                flagged && h("span.flow-flag", { title: "The debugger found something here" }, icon("alert")),
            ),
            h(
                "div.flow-ports",
                {},
                h(
                    "ul.flow-in",
                    {},
                    inputs.map((port) => this.port(port, "in")),
                ),
                h(
                    "ul.flow-out",
                    {},
                    outputs.map((port) => this.port(port, "out")),
                ),
            ),
            h("div.flow-node-foot", {}, this.facts(step, state)),
        );
        this.#nodes.set(id, node);
        return node;
    }

    sources() {
        const given = new Map(this.#given.map((frame) => [frame.name, frame.type]));
        const read = new Set(this.#graph.edges.filter((e) => e.from === "source").map((e) => e.name));
        return [...GIVEN].filter((name) => read.has(name)).map((name) => ({ name, type: given.get(name) }));
    }

    port(port, side) {
        return h(
            "li.flow-port",
            { dataset: { port: `${side}:${port.name}` }, title: port.type ?? "" },
            h("i.flow-dot", { className: `flow-dot ${short(port.type).toLowerCase() || "unknown"}` }),
            h("span", {}, port.name),
            port.type && h("em", {}, short(port.type)),
        );
    }

    state(id, step) {
        if (id === "source") return "done";
        if (this.#running === id) return "running";
        if (!step) return "pending";
        if (!step.ok) return "failed";
        return step.cached ? "cached" : "done";
    }

    facts(step, state) {
        if (!step) return state === "running" ? "running…" : "";
        const rows = step.frames?.[0];
        return [
            step.cached ? "kept" : seconds(step.elapsed ?? 0),
            step.memory && bytes(step.memory.peak),
            rows && `${count(rows.rows)} rows`,
        ]
            .filter(Boolean)
            .join(" · ");
    }

    anchor(id, side, name) {
        const node = this.#nodes.get(id);
        const dot = node?.querySelector(`[data-port="${side}:${CSS.escape(name)}"] .flow-dot`) ?? node;
        if (!dot) return null;
        const box = dot.getBoundingClientRect();
        const origin = this.canvas.getBoundingClientRect();
        return {
            x: box.left - origin.left + box.width / 2,
            y: box.top - origin.top + box.height / 2,
        };
    }

    fit() {
        this.wire();
    }

    wire() {
        this.wires.replaceChildren();
        this.wires.setAttribute("width", this.layers.scrollWidth);
        this.wires.setAttribute("height", this.layers.scrollHeight);
        this.#graph.edges.forEach((edge) => {
            const from = this.anchor(edge.from, "out", edge.name);
            const to = this.anchor(edge.to, "in", edge.name);
            if (!from || !to) return;
            const d = route(from, to);
            const live = this.#running === edge.to;
            const reached = this.#steps.has(edge.to);
            const path = svg("path", { d, class: `flow-wire${live ? " live" : reached ? " reached" : ""}` });
            this.wires.append(path);
            if (!live) return;
            const pulse = svg("circle", { r: 4, class: "flow-pulse" });
            const motion = svg("animateMotion", { dur: "1.1s", repeatCount: "indefinite", path: d });
            pulse.append(motion);
            this.wires.append(pulse);
        });
    }

    inspect(id) {
        this.#picked = id;
        this.#nodes.forEach((node, key) => node.classList.toggle("picked", key === id));
        if (id === null || id === undefined) {
            this.inspector.replaceChildren(h("p.empty", {}, "Run the script, then pick a block to see its data."));
            return;
        }
        if (id === "source") {
            this.inspector.replaceChildren(
                ...[
                    h("h3", {}, "Input"),
                    ...this.#given.map((frame) => this.frame(frame)),
                    !this.#given.length &&
                        h("p.empty", {}, "The table is passed as rows, and as df when pandas is installed."),
                ].filter(Boolean),
            );
            return;
        }
        const block = this.#graph.blocks[id];
        if (!block) return this.inspect(null);
        const step = this.#steps.get(id);
        this.inspector.replaceChildren(
            ...[
                h("h3", {}, block.title),
                h(
                    "p.flow-lines",
                    {},
                    block.line === block.end ? `Line ${block.line}` : `Lines ${block.line}–${block.end}`,
                ),
                step &&
                    h(
                        "dl.flow-numbers",
                        {},
                        h("dt", {}, "Time"),
                        h("dd", {}, step.cached ? "reused from the last run" : seconds(step.elapsed ?? 0)),
                        h("dt", {}, "Peak memory"),
                        h("dd", {}, step.memory ? bytes(step.memory.peak) : "–"),
                    ),
                step?.error && h("pre.flow-error", {}, step.error.trace || step.error.message),
                ...(step?.frames ?? []).map((frame) => this.frame(frame)),
                step && !step.frames?.length && h("p.empty", {}, "This block made no table."),
                block.role === "step" &&
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "Reuse the blocks before this one and run from here",
                            onclick: () => this.run(id),
                        },
                        icon("play"),
                        "Run from here",
                    ),
            ].filter(Boolean),
        );
    }

    frame(frame) {
        const columns = frame.columns ?? [];
        return h(
            "section.flow-frame",
            {},
            h(
                "header",
                {},
                h("strong", {}, frame.name),
                h("span", {}, `${count(frame.rows)} rows · ${columns.length} columns · ${bytes(frame.bytes ?? 0)}`),
            ),
            h(
                "div.flow-table",
                {},
                h(
                    "table",
                    {},
                    h(
                        "thead",
                        {},
                        h(
                            "tr",
                            {},
                            columns.map((c) =>
                                h(
                                    "th",
                                    { title: `${c.nulls} missing · ${c.infinite} infinite` },
                                    h("span", {}, c.name),
                                    h("em", {}, c.dtype),
                                    (c.nulls > 0 || c.infinite > 0) &&
                                        h(
                                            "b.flow-bad",
                                            {},
                                            [c.nulls && `${c.nulls} NaN`, c.infinite && `${c.infinite} ∞`]
                                                .filter(Boolean)
                                                .join(" "),
                                        ),
                                ),
                            ),
                        ),
                    ),
                    h(
                        "tbody",
                        {},
                        (frame.head ?? []).map((row) =>
                            h(
                                "tr",
                                {},
                                row.map((cell) => h("td", {}, cell ?? "")),
                            ),
                        ),
                    ),
                ),
            ),
        );
    }

    debug() {
        const groups = this.#findings;
        this.debugger.replaceChildren(
            groups.length
                ? h(
                      "div.flow-groups",
                      {},
                      groups.map((group) =>
                          h(
                              "section.flow-group",
                              {},
                              h("h4", {}, group.title),
                              h(
                                  "ul",
                                  {},
                                  group.items.map((item) =>
                                      h(
                                          "li",
                                          {},
                                          h(
                                              "button.link",
                                              { type: "button", onclick: () => this.inspect(item.step) },
                                              `${item.step + 1}. ${this.#graph?.blocks[item.step]?.title ?? ""}`,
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
                      this.#steps.size
                          ? "Nothing unusual: no rows lost, no new NaN or infinite values."
                          : "Run the script to watch its data.",
                  ),
        );
    }

    async chart(title, steps, value) {
        const html = await engine.render("bar", {
            title,
            labels: steps.map((step) => `${step.index + 1}. ${step.title}`.slice(0, 16)),
            values: steps.map(value),
            ...CHART,
        });
        const frame = h("iframe", { title, sandbox: "allow-scripts" });
        frame.srcdoc = FRAME_STYLE + html;
        return h("figure.flow-chart", {}, frame);
    }

    async plot() {
        const steps = [...this.#steps.values()].filter((step) => step.role === "step" && !step.cached);
        if (!steps.length) {
            this.charts.replaceChildren(h("p.empty", {}, "Every block was reused, nothing was timed."));
            return;
        }
        const figures = await Promise.all([
            this.chart("Time per block (ms)", steps, (step) => Number(((step.elapsed ?? 0) * 1000).toFixed(2))),
            this.chart("Peak memory per block (KiB)", steps, (step) =>
                Number(((step.memory?.peak ?? 0) / 1024).toFixed(1)),
            ),
        ]).catch((error) => [h("p.empty", {}, String(error?.message ?? error))]);
        this.charts.replaceChildren(...figures);
    }

    adopt(found) {
        if (!found) return;
        this.#given = found.given ?? [];
        found.steps.forEach((step) => this.#steps.set(step.index, step));
        const next = found.plan.findIndex((_, at) => !this.#steps.has(at));
        this.#running = this.#busy && next >= 0 ? next : null;
        this.draw(found.plan);
    }

    async watch(ticket) {
        while (this.#busy) {
            await new Promise((resolve) => setTimeout(resolve, POLL));
            const found = await call("flow.progress", { ticket }).catch(() => null);
            this.#busy && found?.plan?.length && this.adopt(found);
        }
    }

    async fresh() {
        if (store.active === null) return;
        const { removed } = await call("flow.forget", { id: store.active });
        toasts.show(removed ? `Forgot ${removed} kept step${removed === 1 ? "" : "s"}` : "Nothing was kept");
        await this.run(FRESH);
    }

    async run(from) {
        if (store.active === null) return toasts.error("Open a file first");
        if (this.#busy) return;
        preferences.set("flow", this.code.value);
        const ticket = `flow-${Date.now()}`;
        this.#busy = true;
        this.#steps.clear();
        this.#findings = [];
        this.button.disabled = true;
        this.status.textContent = "Running…";
        this.watch(ticket);
        try {
            const found = await call("flow.run", {
                id: store.active,
                code: this.code.value,
                interpreter: this.interpreter.value,
                ticket,
                from: Number.isInteger(from) ? from : FRESH,
            });
            this.#busy = false;
            this.#findings = found.findings;
            this.adopt(found);
            this.report(found);
            await this.plot();
        } catch (error) {
            this.status.textContent = String(error?.message ?? error);
        } finally {
            this.#busy = false;
            this.#running = null;
            this.button.disabled = false;
            this.#graph && requestAnimationFrame(() => this.fit());
        }
    }

    report(found) {
        const { run, steps } = found;
        const kept = steps.filter((step) => step.cached).length;
        const failed = steps.find((step) => !step.ok);
        const outcome = run.stopped
            ? "stopped, it ran too long"
            : failed
              ? `block ${failed.index + 1} failed: ${failed.error?.message ?? ""}`
              : "done";
        this.status.textContent = `${outcome} · ${run.elapsed.toFixed(1)} s${kept ? ` · ${kept} reused` : ""}`;
        failed && this.inspect(failed.index);
        !failed && this.tab(this.#findings.length ? 0 : 1);
    }
}
