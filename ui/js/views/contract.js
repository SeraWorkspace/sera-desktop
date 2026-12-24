import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { contracts, forms } from "../commands/contracts.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { toasts } from "./toast.js";

const KINDS = ["numeric", "categorical", "date"];
const SHOWN = 30;
const HEIGHT = 140;
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";
const QUIET = [{ name: "no_title", args: {} }];

const CLOCK = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" };
const SECONDS = { ...CLOCK, second: "2-digit" };
const DAYS = { month: "2-digit", day: "2-digit", ...CLOCK };
const HOUR = 3_600_000;
const TICKS = 4;
const when = (runs) => {
    const span = runs.at(-1).at - runs[0].at;
    const days = new Set(runs.map((run) => new Date(run.at).toDateString())).size;
    const format = days > 1 ? DAYS : span < HOUR ? SECONDS : CLOCK;
    const last = runs.length - 1;
    const step = Math.max(1, Math.ceil(last / (TICKS - 1)));
    return runs.map((run, at) =>
        at === last || (at % step === 0 && last - at >= step) ? new Date(run.at).toLocaleString(undefined, format) : "",
    );
};

class Monitor {
    #painted = "";
    #html = "";
    #sized = new ResizeObserver(() => this.paint());

    frame(html) {
        const frame = h("iframe.contract-monitor", { title: "Failing rules at each check", sandbox: "allow-scripts" });
        if (html) {
            frame.srcdoc = html;
            frame.dataset.drawn = "";
        }
        return frame;
    }

    hold(frame) {
        this.#sized.disconnect();
        this.current = frame;
        this.#sized.observe(frame);
        return frame;
    }

    element() {
        return this.hold(this.frame(this.#html));
    }

    async paint() {
        const shown = this.current;
        const runs = contracts.history.slice(-SHOWN);
        const width = Math.round(shown?.clientWidth ?? 0);
        if (!width || runs.length < 2 || store.engine !== "ready") return;
        const kwargs = {
            x_labels: when(runs),
            values: runs.map((run) => run.failed),
            width,
            height: HEIGHT,
        };
        const signature = JSON.stringify([kwargs, store.brand]);
        if (signature === this.#painted && shown.srcdoc) return;
        this.#painted = signature;
        const page = await engine.render("line", kwargs).catch(() => null);
        if (!page || shown !== this.current) return;
        const html = [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET].reduce(
            (drawn, call) => engine.apply(drawn, call.name, call.args),
            page,
        );
        this.#html = FRAME_STYLE + html;
        shown.replaceWith(this.hold(this.frame(this.#html)));
    }
}

const monitor = new Monitor();

function outcome(found) {
    return h(
        `li.contract-outcome.${found.passed ? "ok" : "bad"}`,
        {},
        h(
            "span.contract-mark",
            { "aria-label": found.passed ? "Passed" : "Failed" },
            icon(found.passed ? "check" : "alert"),
        ),
        h(
            "span.contract-text",
            {},
            h("strong", {}, found.title, found.clause.column && h("code", { translate: "no" }, found.clause.column)),
            h("small", {}, contracts.describe(found.clause)),
            found.passed || h("small.contract-message", {}, found.message),
        ),
        found.rows.length > 0 &&
            h(
                "button.chip.contract-rows",
                { type: "button", title: "Show these rows in the table", onclick: () => contracts.rows(found) },
                `${count(found.failing)} rows`,
            ),
    );
}

export function contractSection() {
    const report = contracts.report;
    const failing = report?.outcomes.filter((o) => !o.passed).length ?? 0;
    const status = !contracts.exists
        ? h("span.contract-status.none", {}, "No contract")
        : failing
          ? h("span.contract-status.bad", {}, `${failing} failing`)
          : h("span.contract-status.ok", {}, "Passing");
    const outcomes = report?.outcomes ?? [];
    const passing = outcomes.filter((o) => o.passed);
    const body = contracts.exists
        ? [
              contracts.history.length > 1 && h("div.contract-chart", {}, monitor.element()),
              failing > 0 && h("ul.contract-outcomes", {}, outcomes.filter((o) => !o.passed).map(outcome)),
              passing.length > 0 &&
                  h(
                      "details.contract-passing",
                      {
                          open: contracts.unfolded,
                          ontoggle: (event) => (contracts.unfolded = event.target.open),
                      },
                      h("summary", {}, `${passing.length} rules pass`),
                      h("ul.contract-outcomes", {}, passing.map(outcome)),
                  ),
          ]
        : [h("p.explore-note", {}, "Declare what this data must look like, and every open and refresh checks it.")];
    requestAnimationFrame(() => monitor.paint());
    return h(
        "section.contract",
        {},
        h(
            "header.contract-head",
            {},
            h("strong", {}, "Contract"),
            status,
            h("span.spacer"),
            h(
                "button.tool.contract-edit",
                { type: "button", onclick: () => contracts.dialog?.open() },
                contracts.exists ? "Edit…" : "Add…",
            ),
        ),
        body,
    );
}

export class ContractDialog {
    #clauses = [];

    constructor(root) {
        this.root = root;
        this.list = h("ol.contract-clauses");
        this.dialog = h(
            "form.dialog.contract-dialog",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Data contract",
                onsubmit: (event) => {
                    event.preventDefault();
                    this.submit();
                },
                onkeydown: (event) => event.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Data contract"),
            h(
                "p.dialog-text",
                {},
                "Rules this dataset must meet. They are saved next to the data as a readable JSON file and checked on every open, refresh and pipeline change.",
            ),
            this.list,
            h(
                "div.contract-tools",
                {},
                h("button.tool", { type: "button", onclick: () => this.add() }, icon("plus"), "Add rule"),
                h(
                    "button.tool.contract-suggest",
                    { type: "button", onclick: () => this.suggest() },
                    "Suggest from the data",
                ),
                h("span.spacer"),
                h(
                    "button.tool",
                    { type: "button", onclick: () => contracts.import().then(() => this.close()) },
                    "Import…",
                ),
                h("button.tool", { type: "button", onclick: () => contracts.export() }, "Export…"),
            ),
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                h("button.tool.primary.contract-save", { type: "submit" }, "Save"),
            ),
        );
        this.root.append(this.dialog);
        contracts.dialog = this;
    }

    open() {
        if (store.active === null) return;
        this.#clauses = structuredClone(contracts.contract.clauses);
        this.root.hidden = false;
        this.paint();
    }

    close() {
        this.root.hidden = true;
    }

    add() {
        const column = store.schema[0]?.name;
        this.#clauses.push({ rule: "nulls", column, params: {} });
        this.paint();
    }

    async suggest() {
        const drafted = await contracts.suggest();
        this.#clauses = drafted.clauses;
        this.paint();
    }

    async submit() {
        await contracts.save({ clauses: this.#clauses });
        toasts.show(`Saved ${this.#clauses.length} rules`);
        this.close();
    }

    input(clause, field) {
        const value = clause.params?.[field.name];
        const change = (text) => {
            const read = field.read(text);
            clause.params = { ...(clause.params ?? {}) };
            read === undefined ? delete clause.params[field.name] : (clause.params[field.name] = read);
        };
        const control =
            field.kind === "kind"
                ? h(
                      "select",
                      { "aria-label": field.label, onchange: (e) => change(e.target.value) },
                      KINDS.map((kind) => h("option", { value: kind, selected: kind === value }, kind)),
                  )
                : h("input", {
                      type: field.kind === "number" ? "number" : "text",
                      step: "any",
                      placeholder: field.hint,
                      "aria-label": field.label,
                      value: field.show(value),
                      oninput: (e) => change(e.target.value),
                  });
        return h("label.contract-field", {}, h("small", {}, field.label), control);
    }

    row(clause, index) {
        const rule = contracts.rule(clause.rule);
        const form = forms.get(clause.rule);
        const columns = store.schema.map((c) => c.name);
        return h(
            "li.contract-clause",
            {},
            h(
                "select.contract-rule",
                {
                    "aria-label": "Rule",
                    onchange: (e) => {
                        this.#clauses[index] = { rule: e.target.value, column: clause.column, params: {} };
                        this.paint();
                    },
                },
                contracts.rules.map((r) => h("option", { value: r.id, selected: r.id === clause.rule }, r.title)),
            ),
            rule?.scope === "column"
                ? h(
                      "select.contract-column",
                      { "aria-label": "Column", onchange: (e) => (clause.column = e.target.value) },
                      columns.map((name) => h("option", { value: name, selected: name === clause.column }, name)),
                  )
                : h("span.contract-table", {}, "whole table"),
            h(
                "span.contract-params",
                {},
                (form?.fields ?? []).map((field) => this.input(clause, field)),
            ),
            h(
                "button.tool",
                {
                    type: "button",
                    title: "Remove this rule",
                    "aria-label": "Remove this rule",
                    onclick: () => {
                        this.#clauses.splice(index, 1);
                        this.paint();
                    },
                },
                icon("x"),
            ),
        );
    }

    paint() {
        const rows = this.#clauses.map((clause, index) => this.row(clause, index));
        this.list.replaceChildren(...(rows.length ? rows : [h("li.explore-note", {}, "No rule yet.")]));
    }
}
