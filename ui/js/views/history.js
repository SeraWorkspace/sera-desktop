import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { bytes } from "../core/format.js";
import { grammars } from "../engine/syntax.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "./toast.js";

const clock = (time) =>
    new Date(time).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
const day = (time) => new Date(time).toLocaleDateString([], { month: "short", day: "numeric" });
const stamp = (entry) => `[${entry.count ?? " "}]`;
const moment = (entry) => `${clock(entry.time)} ${stamp(entry)}`;

const CHANGES = new Map([
    ["changed", () => "changed"],
    ["added", (entry, other) => `only at ${moment(other)}`],
    ["removed", (entry) => `only at ${moment(entry)}`],
]);
const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
const shown = (variable) => (variable ? `${variable.type} · ${variable.preview}` : "—");

const code = (text, label) => {
    const block = h("pre.travel-code", { dataset: { label } });
    block.append(text === null || text === undefined ? "" : grammars.get("python").paint(text));
    return block;
};

export class HistoryDialog {
    #entries = [];
    #selected = 0;
    #against = null;
    #token = 0;

    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.list = h("ul.travel-list", { role: "listbox", "aria-label": "Runs" });
        this.detail = h("div.travel-detail");
        this.going = h(
            "button.tool.primary",
            { type: "button", onclick: () => this.travel() },
            icon("reset"),
            "Go back here",
        );
        this.clearing = h(
            "button.tool.travel-clear",
            { type: "button", onclick: () => this.forget() },
            "Clear history",
        );
        this.dialog = h(
            "div.dialog.travel",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Run history",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Run history"),
            this.intro,
            h("div.travel-body", {}, this.list, this.detail),
            h(
                "div.dialog-actions",
                {},
                this.clearing,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.going,
            ),
        );
        this.root.append(this.dialog);
    }

    get current() {
        return this.#entries[this.#selected] ?? null;
    }

    async open() {
        if (!store.notebook) return toasts.show("Open a notebook first");
        await notebooks.flush();
        this.#entries = await notebooks.snapshots();
        this.#selected = 0;
        this.#against = null;
        this.root.hidden = false;
        await this.paint();
        (this.current ? this.going : this.dialog.querySelector("button")).focus();
    }

    close() {
        this.root.hidden = true;
        this.detail.replaceChildren();
    }

    get other() {
        const others = this.#entries.filter((_, at) => at !== this.#selected);
        return others.find((entry) => entry.id === this.#against) ?? others[0] ?? null;
    }

    async paint() {
        const total = this.#entries.length;
        this.intro.textContent = total
            ? `${plural(total, "run")} of ${store.notebook.name} are kept with their cells and variables. Compare two points or go back to one.`
            : "No runs yet. Every time a cell runs, its cells and variables are kept here so you can come back to them.";
        this.list.replaceChildren(...this.#entries.map((entry, at) => this.item(entry, at)));
        this.going.disabled = this.clearing.disabled = !this.current;
        await this.describe();
    }

    item(entry, at) {
        return h(
            "li.travel-item",
            {
                role: "option",
                tabindex: "0",
                "aria-selected": String(at === this.#selected),
                onclick: () => this.select(at),
                onkeydown: (e) => (e.key === "Enter" || e.key === " ") && this.select(at),
            },
            h("span.travel-time", { title: day(entry.time) }, clock(entry.time)),
            h("span.travel-count", {}, stamp(entry)),
            h("span.travel-label", {}, entry.label || "Empty cell"),
            h("span.travel-meta", {}, plural(entry.variables?.length ?? 0, "variable")),
        );
    }

    select(at) {
        this.#selected = at;
        this.#against = null;
        return this.paint();
    }

    async describe() {
        const entry = this.current;
        const token = ++this.#token;
        if (!entry) return this.detail.replaceChildren();
        const other = this.other;
        const diff = other ? await notebooks.compare(entry.id, other.id).catch(() => null) : null;
        if (token !== this.#token) return;
        this.detail.replaceChildren(
            h(
                "header.travel-head",
                {},
                h("strong", {}, `Cell ${stamp(entry)} · ${entry.label || "Empty cell"}`),
                h(
                    "span.travel-facts",
                    {},
                    [
                        `${day(entry.time)} ${clock(entry.time)}`,
                        plural(entry.saved?.length ?? 0, "variable") + " kept",
                        bytes(entry.bytes ?? 0),
                    ].join(" · "),
                ),
            ),
            ...(entry.skipped?.length
                ? [h("p.travel-note", {}, `Not kept, too large or not serialisable: ${entry.skipped.join(", ")}`)]
                : []),
            ...(other
                ? [this.against(other), ...this.changes(diff, entry, other)]
                : [h("p.travel-empty", {}, "Run more cells to compare points in time.")]),
        );
    }

    against(other) {
        const picker = h(
            "select.travel-against",
            {
                "aria-label": "Compare with",
                onchange: () => {
                    this.#against = Number(picker.value);
                    this.describe();
                },
            },
            ...this.#entries
                .filter((_, at) => at !== this.#selected)
                .map((entry) =>
                    h(
                        "option",
                        { value: String(entry.id), selected: entry.id === other.id },
                        `${clock(entry.time)} · ${stamp(entry)} ${entry.label || "Empty cell"}`,
                    ),
                ),
        );
        return h("label.travel-compare", {}, "Compared with", picker);
    }

    changes(diff, entry, other) {
        if (!diff) return [h("p.travel-empty", {}, "These two points could not be compared.")];
        const [first, second] = [moment(entry), moment(other)];
        const cells = diff.cells.map((cell) =>
            h(
                "div.travel-cell",
                { dataset: { change: cell.change } },
                h("span.travel-change", {}, `Cell ${cell.index + 1} · ${CHANGES.get(cell.change)(entry, other)}`),
                h("div.travel-pair", {}, code(cell.before, first), code(cell.after, second)),
            ),
        );
        const variables = diff.variables.length
            ? h(
                  "table.travel-variables",
                  {},
                  h("thead", {}, h("tr", {}, h("th", {}, "Variable"), h("th", {}, first), h("th", {}, second))),
                  h(
                      "tbody",
                      {},
                      ...diff.variables.map((variable) =>
                          h(
                              "tr",
                              { dataset: { change: variable.change } },
                              h("td", {}, variable.name),
                              h("td", {}, shown(variable.before)),
                              h("td", {}, shown(variable.after)),
                          ),
                      ),
                  ),
              )
            : h("p.travel-empty", {}, "Same variables at both points.");
        return [
            h("h3.travel-heading", {}, plural(diff.cells.length, "cell") + " differ"),
            ...(cells.length ? cells : [h("p.travel-empty", {}, "The cells are the same at both points.")]),
            h("h3.travel-heading", {}, plural(diff.variables.length, "variable") + " differ"),
            variables,
        ];
    }

    async travel() {
        const entry = this.current;
        if (!entry) return;
        try {
            await notebooks.travel(entry.id);
            this.close();
        } catch (error) {
            toasts.error(error);
        }
    }

    async forget() {
        try {
            await notebooks.forget();
            this.#entries = [];
            this.#selected = 0;
            await this.paint();
        } catch (error) {
            toasts.error(error);
        }
    }
}
