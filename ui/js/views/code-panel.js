import { h } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { actions } from "../commands/actions.js";
import { layout } from "../layout/layout.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const PANEL = "code";
const DIALECTS = [
    ["pandas", "pandas"],
    ["polars", "Polars"],
];

export class CodePanel extends View {
    #key = "";
    #code = "";

    constructor(root) {
        super(root, ["active", "processes", "revision"]);
        layout.on("docks", () => this.render());
        this.text = h("pre.column-code.code-panel");
        this.note = h("p.explore-note");
        this.dialect = h(
            "select",
            { "aria-label": "Library", onchange: () => this.pick(this.dialect.value) },
            DIALECTS.map(([id, title]) => h("option", { value: id }, title)),
        );
    }

    pick(dialect) {
        preferences.set("dialect", dialect);
        this.render();
    }

    async load(key, dialect) {
        const found = await call("code.processes", { id: store.active, dialect });
        if (key !== this.#key) return;
        this.#code = found.code;
        this.text.textContent = found.code;
        this.note.textContent = found.steps
            ? `${found.steps} line${found.steps === 1 ? "" : "s"} follow the processes`
            : "No process yet: the code reads the whole file";
    }

    refresh() {
        const dialect = preferences.get("dialect", "pandas");
        this.dialect.value = DIALECTS.some(([id]) => id === dialect) ? dialect : "pandas";
        const key = `${store.active}:${store.revision}:${JSON.stringify(store.processes)}:${this.dialect.value}`;
        if (key === this.#key || layout.folded(PANEL)) return;
        this.#key = key;
        this.load(key, this.dialect.value).catch((error) => toasts.error(error));
    }

    async copy() {
        await navigator.clipboard.writeText(this.#code);
        toasts.show("Copied the code");
    }

    render() {
        if (store.active === null) {
            this.fill(h("p.empty", {}, "Open a dataset to see its filters as pandas or Polars code."));
            return;
        }
        this.refresh();
        const guest = store.live.mode === "guest";
        this.fill(
            h(
                "div.code-tools",
                {},
                this.dialect,
                h("button.tool", { type: "button", onclick: () => this.copy() }, "Copy"),
            ),
            this.text,
            this.note,
            !guest &&
                h(
                    "div.code-tools",
                    {},
                    h(
                        "button.tool",
                        { type: "button", onclick: () => notebooks.insert(this.#code) },
                        "Add to notebook",
                    ),
                    h(
                        "button.tool",
                        { type: "button", onclick: () => actions.python.open(this.#code) },
                        "Run in Python…",
                    ),
                ),
        );
    }
}
