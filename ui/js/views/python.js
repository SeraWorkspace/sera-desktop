import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const EXAMPLE = `import seraplot as sp

totals = {}
for row in rows:
    totals[row["region"]] = totals.get(row["region"], 0) + (row["revenue"] or 0)

show(sp.bar("Revenue by region", labels=list(totals), values=list(totals.values())))
`;

const FRAME_STYLE = "<style>html,body{margin:0;height:100%;overflow:hidden}</style>";

export class PythonDialog {
    #urls = [];

    constructor(root) {
        this.root = root;
        this.code = h("textarea.python-code", {
            spellcheck: false,
            "aria-label": "Python script",
            onkeydown: (e) => this.key(e),
        });
        this.interpreter = h("input.python-interpreter", { "aria-label": "Python interpreter", placeholder: "python" });
        this.status = h("span.python-status");
        this.log = h("pre.python-log");
        this.charts = h("div.python-charts");
        this.button = h("button.tool.primary", { type: "button", onclick: () => this.run() }, "Run");
        this.dialog = h(
            "div.dialog.python",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Run a Python script",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Run a Python script"),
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
                ", or leave them in variables. It runs with your Python, in the file's folder.",
            ),
            h("div.python-body", {}, this.code, h("div.python-output", {}, this.charts, this.log)),
            h(
                "div.dialog-actions",
                {},
                h("label.python-field", {}, "Interpreter", this.interpreter),
                this.status,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
    }

    async open(code) {
        const { interpreter } = await call("python.setup");
        this.interpreter.value = interpreter;
        this.code.value = code ?? preferences.get("python", EXAMPLE);
        this.root.hidden = false;
        this.code.focus();
    }

    close() {
        this.root.hidden = true;
    }

    key(event) {
        if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
            event.preventDefault();
            this.run();
        } else if (event.key === "Tab") {
            event.preventDefault();
            this.code.setRangeText("    ", this.code.selectionStart, this.code.selectionEnd, "end");
        }
    }

    async run() {
        if (store.active === null) return toasts.error("Open a file first");
        preferences.set("python", this.code.value);
        this.button.disabled = true;
        this.status.textContent = "Running…";
        try {
            const result = await call("python.run", {
                id: store.active,
                code: this.code.value,
                interpreter: this.interpreter.value,
            });
            this.show(result.run);
        } catch (error) {
            this.status.textContent = "";
            this.log.textContent = String(error?.message ?? error);
            this.log.className = "python-log failed";
        } finally {
            this.button.disabled = false;
        }
    }

    show(run) {
        const outcome = run.stopped ? "stopped, it ran too long" : run.ok ? "done" : `failed (exit ${run.status})`;
        this.status.textContent = `${outcome} · ${run.elapsed.toFixed(1)} s · ${run.charts.length} chart${run.charts.length === 1 ? "" : "s"}`;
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
