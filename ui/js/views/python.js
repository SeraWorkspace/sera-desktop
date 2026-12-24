import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { count } from "../core/format.js";
import { scripts } from "../commands/scripts.js";
import { painted } from "../engine/syntax.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const EXAMPLE = `import seraplot as sp

totals = {}
for row in rows:
    totals[row["region"]] = totals.get(row["region"], 0) + (row["revenue"] or 0)

show(sp.bar("Revenue by region", labels=list(totals), values=list(totals.values())))
`;

const SCRIPT = "pythonScript";
const UNSAVED = "Unsaved script";
const FRAME_STYLE = "<style>html,body{margin:0;height:100%;overflow:hidden}</style>";

const OUTCOMES = [
    [(run) => run.stopped, "failed", () => "Stopped, it ran too long"],
    [(run) => run.ok, "ok", () => "Done"],
    [() => true, "failed", (run) => `Failed · exit ${run.status}`],
];

const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

export class PythonDialog {
    #urls = [];

    constructor(root) {
        this.root = root;
        this.code = h("textarea.python-code", {
            spellcheck: false,
            wrap: "off",
            "aria-label": "Python script",
            onkeydown: (e) => this.key(e),
            oninput: () => this.number(),
            onscroll: () => (this.lines.scrollTop = this.code.scrollTop),
        });
        this.lines = h("pre.python-gutter", { "aria-hidden": "true" });
        this.paint = painted(this.code, "python");
        this.file = h("span.python-file", {}, UNSAVED);
        this.interpreter = h("input.python-interpreter", { "aria-label": "Python interpreter", placeholder: "python" });
        this.status = h("span.python-status");
        this.log = h("pre.python-log");
        this.charts = h("div.python-charts");
        this.made = h("div.python-result");
        this.button = h(
            "button.tool.primary.python-run",
            { type: "button", onclick: () => this.run() },
            icon("play"),
            "Run",
        );
        this.dialog = h(
            "div.dialog.python",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Run a Python script",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h(
                "header.python-head",
                {},
                h("span.python-badge", {}, "py"),
                h("div.python-names", {}, h("h2.dialog-title", {}, "Run a Python script"), this.file),
                h(
                    "div.python-files",
                    {},
                    h(
                        "button.tool",
                        { type: "button", title: "Open a .py file from your computer", onclick: () => this.load() },
                        icon("folder"),
                        "Open .py…",
                    ),
                    h(
                        "button.tool",
                        { type: "button", title: "Save this script as a .py file", onclick: () => this.store() },
                        icon("download"),
                        "Save as…",
                    ),
                    h(
                        "button.tool",
                        {
                            type: "button",
                            title: "See this script as a graph of its data operations",
                            onclick: () => this.visualize(),
                        },
                        icon("pulse"),
                        "Pipeline",
                    ),
                    h(
                        "button.tool",
                        { type: "button", title: "Start again from the example", onclick: () => this.reset() },
                        icon("reset"),
                        "Example",
                    ),
                ),
            ),
            h(
                "p.dialog-text",
                {},
                "The script gets the current table as ",
                h("code", {}, "rows"),
                " (a list of dicts), ",
                h("code", {}, "df"),
                " (a pandas DataFrame when pandas is installed) and ",
                h("code", {}, "table_path"),
                ". Pass SeraPlot charts to ",
                h("code", {}, "show(chart, title)"),
                ", or leave them in variables. A DataFrame left in ",
                h("code", {}, "result"),
                " comes back as a dataset. It runs with your Python, in the file's folder.",
            ),
            h(
                "div.python-body",
                {},
                h(
                    "section.python-pane",
                    { "aria-label": "Script" },
                    h("div.pane-head", {}, h("span", {}, "Script"), h("kbd", {}, "Ctrl+Enter to run")),
                    h("div.python-editor", {}, this.lines, h("div.code-field.nowrap", {}, this.paint, this.code)),
                ),
                h(
                    "section.python-pane",
                    { "aria-label": "Output" },
                    h("div.pane-head", {}, h("span", {}, "Output"), this.status),
                    h("div.python-output", {}, this.made, this.charts, this.log),
                ),
            ),
            h(
                "div.dialog-actions",
                {},
                h("label.python-field", {}, "Interpreter", this.interpreter),
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
    }

    async open(source = null) {
        const { interpreter } = await call("python.setup");
        this.interpreter.value = interpreter;
        const file = typeof source === "string" ? { code: source, file: UNSAVED, path: UNSAVED } : source;
        file ? this.adopt(file) : this.write(preferences.get(SCRIPT, EXAMPLE), this.file.textContent);
        this.root.hidden = false;
        this.code.focus();
    }

    async visualize() {
        const { actions } = await import("../commands/actions.js");
        const code = this.code.value;
        this.close();
        actions.flow.open(code, { key: `python:${this.file.textContent || "script"}`, name: this.file.textContent });
    }

    close() {
        this.root.hidden = true;
    }

    write(code, name = UNSAVED) {
        this.code.value = code;
        this.file.textContent = name;
        this.file.title = name;
        this.code.repaint();
        this.number();
    }

    adopt(file) {
        this.write(file.code, file.file);
        this.file.title = file.path;
        preferences.set(SCRIPT, file.code);
    }

    reset() {
        this.write(EXAMPLE);
        preferences.set(SCRIPT, EXAMPLE);
        this.code.focus();
    }

    async load() {
        try {
            const file = await scripts.pick("python");
            file && this.adopt(file);
        } catch (error) {
            toasts.error(error);
        }
        this.code.focus();
    }

    async store() {
        const name = this.file.textContent === UNSAVED ? "script" : this.file.textContent.replace(/\.py$/i, "");
        try {
            const file = await scripts.write(name, this.code.value, "python");
            if (!file) return;
            this.file.textContent = file.file;
            this.file.title = file.path;
        } catch (error) {
            toasts.error(error);
        }
    }

    number() {
        const lines = this.code.value.split("\n").length;
        this.lines.textContent = Array.from({ length: lines }, (_, i) => i + 1).join("\n");
        this.lines.scrollTop = this.code.scrollTop;
    }

    key(event) {
        if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            this.run();
        } else if (event.key === "Tab") {
            event.preventDefault();
            this.code.setRangeText("    ", this.code.selectionStart, this.code.selectionEnd, "end");
            this.code.repaint();
        }
    }

    state(kind, text) {
        this.status.className = `python-status ${kind}`;
        this.status.textContent = text;
    }

    async run() {
        if (store.active === null) return toasts.error("Open a file first");
        preferences.set(SCRIPT, this.code.value);
        this.button.disabled = true;
        this.state("running", "Running…");
        try {
            const result = await call("python.run", {
                id: store.active,
                code: this.code.value,
                interpreter: this.interpreter.value,
            });
            this.show(result.run);
            await this.produced(result.result, result.run.result);
        } catch (error) {
            this.state("failed", "Could not run");
            this.log.textContent = String(error?.message ?? error);
            this.log.className = "python-log failed";
        } finally {
            this.button.disabled = false;
        }
    }

    async produced(dataset, returned) {
        const skipped = returned?.skipped;
        this.made.replaceChildren();
        skipped && this.made.append(h("span.python-result-note", {}, `result is a ${skipped}, not a DataFrame`));
        if (!dataset) return;
        const { actions } = await import("../commands/actions.js");
        await actions.refresh();
        this.made.append(
            h("span.python-result-name", {}, icon("table"), dataset.name),
            h(
                "span.python-result-note",
                {},
                `${count(dataset.rows)} rows × ${count(dataset.columns)} columns, from ${dataset.producer?.notebook ?? ""}`,
            ),
            h(
                "button.tool.python-result-open",
                {
                    type: "button",
                    onclick: async () => {
                        this.close();
                        await actions.activate(dataset.id);
                        store.set({ mode: "table" });
                    },
                },
                "Open",
            ),
        );
    }

    show(run) {
        const [, kind, outcome] = OUTCOMES.find(([matches]) => matches(run));
        this.state(kind, `${outcome(run)} · ${run.elapsed.toFixed(1)} s · ${plural(run.charts.length, "chart")}`);
        this.log.textContent = [run.stdout, run.stderr].filter(Boolean).join("\n") || "No output";
        this.log.className = `python-log${run.ok ? "" : " failed"}`;
        this.#urls.forEach((url) => URL.revokeObjectURL(url));
        this.#urls = run.charts.map(({ html }) =>
            URL.createObjectURL(new Blob([FRAME_STYLE + html], { type: "text/html" })),
        );
        this.charts.replaceChildren(
            ...run.charts.map(({ title }, at) =>
                h(
                    "figure.python-chart",
                    {},
                    h("figcaption", {}, title),
                    h("iframe", { title, sandbox: "allow-scripts", src: this.#urls[at] }),
                ),
            ),
        );
    }
}
