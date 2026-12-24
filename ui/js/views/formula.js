import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";

const WORD = /[A-Za-z0-9_]/;
const SAFE = /^[A-Za-z_][A-Za-z0-9_]*$/;
const RESERVED = new Set(["and", "or", "not", "true", "false", "null"]);
const LANGUAGES = [
    ["pandas", "pandas"],
    ["polars", "Polars"],
    ["sql", "SQL"],
];
const SHOWN = 8;

const reference = (name) => (SAFE.test(name) && !RESERVED.has(name.toLowerCase()) ? name : `[${name}]`);

const shown = (value) => {
    if (value === null || value === undefined) return "";
    if (typeof value === "number")
        return Number.isInteger(value) ? String(value) : String(Math.round(value * 1e6) / 1e6);
    return String(value);
};

export class FormulaDialog {
    #timer = 0;
    #asked = 0;
    #picked = 0;
    #matches = [];
    #language = "pandas";

    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title");
        this.name = h("input.formula-name", { "aria-label": "Column name", spellcheck: false });
        this.code = h("textarea.formula-code", {
            "aria-label": "Formula",
            spellcheck: false,
            rows: 3,
            placeholder: "revenue - cost",
            autocomplete: "off",
        });
        this.suggest = h("ul.formula-suggest", { role: "listbox", "aria-label": "Suggestions", hidden: true });
        this.fault = h("div.formula-fault", { role: "alert", hidden: true });
        this.kind = h("span.formula-type");
        this.preview = h("div.formula-preview", { role: "region", "aria-label": "Preview" });
        this.tabs = h("div.formula-tabs", { role: "tablist", "aria-label": "Code" });
        this.translation = h("pre.formula-translation");
        this.search = h("input.formula-search", {
            type: "search",
            "aria-label": "Search functions",
            placeholder: "Search functions",
        });
        this.list = h("div.formula-functions", { role: "list", "aria-label": "Functions" });
        this.save = h("button.tool.primary", { type: "submit" }, "Add column");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.formula-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Formula column" },
            this.title,
            h(
                "div.formula-body",
                {},
                h(
                    "section.formula-main",
                    {},
                    h("label.field", {}, h("span", {}, "Name"), this.name),
                    h(
                        "label.field.formula-field",
                        {},
                        h("span", {}, "Formula"),
                        h("div.formula-editor", {}, this.code, this.suggest),
                    ),
                    this.fault,
                    h("div.formula-head", {}, h("span", {}, "First rows"), this.kind),
                    this.preview,
                    this.tabs,
                    this.translation,
                ),
                h("aside.formula-reference", { "aria-label": "Function reference" }, this.search, this.list),
            ),
            h("div.dialog-actions", {}, h("span.spacer"), this.cancel, this.save),
        );
        this.root.append(this.dialog);
        this.code.addEventListener("input", () => {
            this.complete();
            this.schedule();
        });
        this.code.addEventListener("keydown", (event) => this.keys(event));
        this.code.addEventListener("click", () => this.complete());
        this.code.addEventListener("blur", () => setTimeout(() => (this.suggest.hidden = true), 150));
        this.name.addEventListener("input", () => this.validate());
        this.search.addEventListener("input", () => this.reference());
    }

    word() {
        const text = this.code.value;
        const end = this.code.selectionStart;
        const open = text.lastIndexOf("[", end - 1);
        if (open >= 0 && !text.slice(open, end).includes("]"))
            return { start: open, end, text: text.slice(open + 1, end), quoted: true };
        let start = end;
        while (start > 0 && WORD.test(text[start - 1])) start -= 1;
        return { start, end, text: text.slice(start, end), quoted: false };
    }

    complete() {
        const word = this.word();
        const needle = word.text.toLowerCase();
        if (!needle && !word.quoted) return this.close();
        const columns = store.sourceColumns
            .filter((name) => name.toLowerCase().includes(needle))
            .map((name) => ({ kind: "column", label: name, insert: reference(name) }));
        const functions = word.quoted
            ? []
            : (this.catalog?.functions ?? [])
                  .filter((f) => f.name.startsWith(needle))
                  .map((f) => ({ kind: "function", label: f.signature, insert: `${f.name}(`, summary: f.summary }));
        this.#matches = [...columns, ...functions].slice(0, 8);
        this.#picked = 0;
        if (!this.#matches.length || (this.#matches.length === 1 && this.#matches[0].insert === word.text))
            return this.close();
        this.drawSuggest();
    }

    drawSuggest() {
        this.suggest.replaceChildren(
            ...this.#matches.map((match, at) =>
                h(
                    "li.formula-match",
                    {
                        role: "option",
                        className: `formula-match ${match.kind}${at === this.#picked ? " on" : ""}`,
                        "aria-selected": String(at === this.#picked),
                        onmousedown: (event) => {
                            event.preventDefault();
                            this.insert(match);
                        },
                    },
                    h("span.formula-match-kind", {}, match.kind === "column" ? icon("table") : icon("code")),
                    h("code", {}, match.label),
                    match.summary && h("span.formula-match-note", {}, match.summary),
                ),
            ),
        );
        this.suggest.hidden = false;
    }

    close() {
        this.#matches = [];
        this.suggest.hidden = true;
    }

    insert(match) {
        const word = this.word();
        const text = this.code.value;
        this.code.value = text.slice(0, word.start) + match.insert + text.slice(word.end);
        const caret = word.start + match.insert.length;
        this.code.setSelectionRange(caret, caret);
        this.code.focus();
        this.close();
        this.schedule();
    }

    keys(event) {
        if (this.suggest.hidden || !this.#matches.length) {
            if (event.key === "Enter" && !event.shiftKey) {
                event.preventDefault();
                this.dialog.requestSubmit();
            }
            return;
        }
        const moves = { ArrowDown: 1, ArrowUp: -1 };
        if (event.key in moves) {
            event.preventDefault();
            this.#picked = (this.#picked + moves[event.key] + this.#matches.length) % this.#matches.length;
            this.drawSuggest();
        } else if (event.key === "Enter" || event.key === "Tab") {
            event.preventDefault();
            this.insert(this.#matches[this.#picked]);
        } else if (event.key === "Escape") {
            event.preventDefault();
            event.stopPropagation();
            this.close();
        }
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.refresh(), 180);
    }

    async refresh() {
        const asked = ++this.#asked;
        const expression = this.code.value;
        this.result = expression.trim()
            ? await this.load({ expression }).catch((error) => ({
                  fault: { message: String(error?.message ?? error), start: 0, end: 0 },
              }))
            : null;
        if (asked !== this.#asked) return;
        this.draw();
    }

    draw() {
        const result = this.result;
        const fault = result?.fault;
        this.fault.hidden = !fault;
        if (fault) {
            const text = this.code.value;
            const end = Math.max(fault.end, fault.start + 1);
            this.fault.replaceChildren(
                h("p", {}, icon("alert"), fault.message),
                h(
                    "code.formula-mark",
                    {},
                    h("span", {}, text.slice(0, fault.start)),
                    h("span.formula-bad", {}, text.slice(fault.start, end) || " "),
                    h("span", {}, text.slice(end)),
                ),
            );
        }
        this.kind.textContent = result && !fault ? result.type : "";
        this.preview.replaceChildren(this.table(result && !fault ? result : null));
        this.tabs.replaceChildren(
            ...LANGUAGES.map(([id, label]) =>
                h(
                    "button.formula-tab",
                    {
                        type: "button",
                        role: "tab",
                        className: `formula-tab${id === this.#language ? " on" : ""}`,
                        "aria-selected": String(id === this.#language),
                        onclick: () => {
                            this.#language = id;
                            this.draw();
                        },
                    },
                    label,
                ),
            ),
        );
        this.translation.textContent = result?.code?.[this.#language] ?? "";
        this.validate();
    }

    table(result) {
        if (!result)
            return h(
                "p.empty",
                {},
                this.code.value.trim()
                    ? "Fix the formula to see its result."
                    : "Write a formula to see its result on the first rows.",
            );
        const name = this.name.value.trim() || "result";
        return h(
            "table.formula-rows",
            {},
            h("thead", {}, h("tr", {}, ...result.columns.map((c) => h("th", {}, c)), h("th.formula-out", {}, name))),
            h(
                "tbody",
                {},
                ...result.rows.slice(0, SHOWN).map((row) =>
                    h(
                        "tr",
                        {},
                        ...row.inputs.map((value) =>
                            h("td", { className: typeof value === "number" ? "num" : "" }, shown(value)),
                        ),
                        h(
                            "td.formula-out",
                            {
                                className: `formula-out${typeof row.value === "number" ? " num" : ""}`,
                            },
                            row.value === null ? h("span.formula-blank", {}, "empty") : shown(row.value),
                        ),
                    ),
                ),
            ),
        );
    }

    validate() {
        const ready = this.name.value.trim() && this.code.value.trim() && this.result && !this.result.fault;
        this.save.disabled = !ready;
    }

    reference() {
        const needle = this.search.value.trim().toLowerCase();
        const matching = (this.catalog?.functions ?? []).filter(
            (f) => !needle || f.name.includes(needle) || f.summary.toLowerCase().includes(needle),
        );
        const groups = (this.catalog?.groups ?? []).filter((group) => matching.some((f) => f.group === group));
        this.list.replaceChildren(
            ...groups.flatMap((group) => [
                h("h3.formula-group", {}, group),
                ...matching
                    .filter((f) => f.group === group)
                    .map((f) =>
                        h(
                            "button.formula-function",
                            {
                                type: "button",
                                role: "listitem",
                                title: `Insert ${f.name}`,
                                onclick: () => this.insert({ insert: `${f.name}(` }),
                            },
                            h("code", {}, f.signature),
                            h("span", {}, f.summary),
                            h("code.formula-example", {}, f.example),
                        ),
                    ),
            ]),
        );
    }

    ask(draft, catalog, load) {
        this.catalog = catalog;
        this.load = load;
        this.result = null;
        this.title.textContent = draft.index === null ? "Add a formula column" : `Edit ${draft.name}`;
        this.save.textContent = draft.index === null ? "Add column" : "Save";
        this.name.value = draft.name;
        this.code.value = draft.expression;
        this.search.value = "";
        this.reference();
        this.draw();
        this.close();
        this.root.hidden = false;
        this.code.focus();
        this.code.setSelectionRange(this.code.value.length, this.code.value.length);
        draft.expression && this.refresh();
        return new Promise((resolve) => {
            const finish = (value) => {
                clearTimeout(this.#timer);
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                clearTimeout(this.#timer);
                await this.refresh();
                if (this.save.disabled) return;
                finish({ name: this.name.value.trim(), expression: this.code.value.trim() });
            };
            this.cancel.onclick = () => finish(null);
            this.dialog.onkeydown = (event) => {
                if (event.key === "Escape" && this.suggest.hidden) finish(null);
            };
        });
    }
}
