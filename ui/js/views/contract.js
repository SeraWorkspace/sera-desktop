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
const TICKS = 4;
const HOUR = 3_600_000;

const FRAME_STYLE = [
    "<style>",
    "html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}",
    "</style>",
].join("");

const QUIET = [{ name: "no_title", args: {} }];

const CLOCK = { hour: "2-digit", minute: "2-digit", hourCycle: "h23" };
const SECONDS = { ...CLOCK, second: "2-digit" };
const DAYS = { month: "2-digit", day: "2-digit", ...CLOCK };

const TEXTS = {
    empty: "Declare what this data must look like, and every open and refresh checks it.",
    about: [
        "Rules this dataset must meet.",
        "They are saved next to the data as a readable JSON file",
        "and checked on every open, refresh and pipeline change.",
    ].join(" "),
    monitor: "Failing rules at each check",
    rows: "Show these rows in the table",
    remove: "Remove this rule",
    suggest: "Suggest from the data",
};

function clock(runs) {
    const span = runs.at(-1).at - runs[0].at;
    const days = new Set(runs.map((run) => new Date(run.at).toDateString())).size;

    if (days > 1) return DAYS;

    return span < HOUR ? SECONDS : CLOCK;
}

function when(runs) {
    const format = clock(runs);
    const last = runs.length - 1;
    const step = Math.max(1, Math.ceil(last / (TICKS - 1)));
    const shown = (at) => at === last || (at % step === 0 && last - at >= step);

    const label = (run) => new Date(run.at).toLocaleString(undefined, format);

    return runs.map((run, at) => (shown(at) ? label(run) : ""));
}

const option = (value, label, chosen) => h("option", { value, selected: value === chosen }, label);

class Monitor {
    #painted = "";
    #html = "";
    #sized = new ResizeObserver(() => this.paint());

    frame(html) {
        const attributes = { title: TEXTS.monitor, sandbox: "allow-scripts" };
        const frame = h("iframe.contract-monitor", attributes);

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

    styled(page) {
        const calls = [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET];

        return calls.reduce((drawn, call) => engine.apply(drawn, call.name, call.args), page);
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

        this.#html = FRAME_STYLE + this.styled(page);
        shown.replaceWith(this.hold(this.frame(this.#html)));
    }
}

const monitor = new Monitor();

class Outcome {
    constructor(found) {
        this.found = found;
    }

    mark() {
        const { passed } = this.found;
        const label = passed ? "Passed" : "Failed";

        return h("span.contract-mark", { "aria-label": label }, icon(passed ? "check" : "alert"));
    }

    text() {
        const { found } = this;
        const column = found.clause.column && h("code", { translate: "no" }, found.clause.column);

        return h(
            "span.contract-text",
            {},
            h("strong", {}, found.title, column),
            h("small", {}, contracts.describe(found.clause)),
            found.passed || h("small.contract-message", {}, found.message),
        );
    }

    rows() {
        const { found } = this;

        if (!found.rows.length) return null;

        const attributes = {
            type: "button",
            title: TEXTS.rows,
            onclick: () => contracts.rows(found),
        };

        return h("button.chip.contract-rows", attributes, `${count(found.failing)} rows`);
    }

    element() {
        const state = this.found.passed ? "ok" : "bad";

        return h(`li.contract-outcome.${state}`, {}, this.mark(), this.text(), this.rows());
    }
}

const outcome = (found) => new Outcome(found).element();

class Section {
    constructor() {
        this.outcomes = contracts.report?.outcomes ?? [];
        this.failing = this.outcomes.filter((o) => !o.passed);
        this.passing = this.outcomes.filter((o) => o.passed);
    }

    status() {
        if (!contracts.exists) return h("span.contract-status.none", {}, "No contract");

        if (this.failing.length) {
            return h("span.contract-status.bad", {}, `${this.failing.length} failing`);
        }

        return h("span.contract-status.ok", {}, "Passing");
    }

    head() {
        const edit = {
            type: "button",
            onclick: () => contracts.dialog?.open(),
        };

        return h(
            "header.contract-head",
            {},
            h("strong", {}, "Contract"),
            this.status(),
            h("span.spacer"),
            h("button.tool.contract-edit", edit, contracts.exists ? "Edit…" : "Add…"),
        );
    }

    folded() {
        if (!this.passing.length) return null;

        const attributes = {
            open: contracts.unfolded,
            ontoggle: (event) => (contracts.unfolded = event.target.open),
        };

        return h(
            "details.contract-passing",
            attributes,
            h("summary", {}, `${this.passing.length} rules pass`),
            h("ul.contract-outcomes", {}, this.passing.map(outcome)),
        );
    }

    body() {
        if (!contracts.exists) return [h("p.explore-note", {}, TEXTS.empty)];

        const charted = contracts.history.length > 1;
        const chart = charted && h("div.contract-chart", {}, monitor.element());

        const failing = this.failing.length > 0;
        const broken = failing && h("ul.contract-outcomes", {}, this.failing.map(outcome));

        return [chart, broken, this.folded()];
    }

    element() {
        requestAnimationFrame(() => monitor.paint());

        return h("section.contract", {}, this.head(), this.body());
    }
}

export function contractSection() {
    return new Section().element();
}

export class ContractDialog {
    #clauses = [];

    constructor(root) {
        this.root = root;
        this.list = h("ol.contract-clauses");
        this.dialog = this.form();

        this.root.append(this.dialog);
        contracts.dialog = this;
    }

    form() {
        const attributes = {
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "Data contract",
            onsubmit: (event) => {
                event.preventDefault();
                this.submit();
            },
            onkeydown: (event) => event.key === "Escape" && this.close(),
        };

        return h(
            "form.dialog.contract-dialog",
            attributes,
            h("h2.dialog-title", {}, "Data contract"),
            h("p.dialog-text", {}, TEXTS.about),
            this.list,
            this.tools(),
            this.footer(),
        );
    }

    tool(selector, label, run, glyph = null) {
        return h(selector, { type: "button", onclick: run }, glyph && icon(glyph), label);
    }

    tools() {
        const imported = () => contracts.import().then(() => this.close());

        return h(
            "div.contract-tools",
            {},
            this.tool("button.tool", "Add rule", () => this.add(), "plus"),
            this.tool("button.tool.contract-suggest", TEXTS.suggest, () => this.suggest()),
            h("span.spacer"),
            this.tool("button.tool", "Import…", imported),
            this.tool("button.tool", "Export…", () => contracts.export()),
        );
    }

    footer() {
        return h(
            "div.dialog-actions",
            {},
            this.tool("button.tool", "Cancel", () => this.close()),
            h("button.tool.primary.contract-save", { type: "submit" }, "Save"),
        );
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

    change(clause, field, text) {
        const read = field.read(text);
        const params = { ...(clause.params ?? {}) };

        if (read === undefined) delete params[field.name];
        else params[field.name] = read;

        clause.params = params;
    }

    control(clause, field) {
        const value = clause.params?.[field.name];
        const changed = (event) => this.change(clause, field, event.target.value);

        if (field.kind === "kind") {
            const kinds = KINDS.map((kind) => option(kind, kind, value));

            return h("select", { "aria-label": field.label, onchange: changed }, kinds);
        }

        return h("input", {
            type: field.kind === "number" ? "number" : "text",
            step: "any",
            placeholder: field.hint,
            "aria-label": field.label,
            value: field.show(value),
            oninput: changed,
        });
    }

    input(clause, field) {
        const caption = h("small", {}, field.label);

        return h("label.contract-field", {}, caption, this.control(clause, field));
    }

    picker(clause, index) {
        const chosen = (event) => {
            this.#clauses[index] = { rule: event.target.value, column: clause.column, params: {} };
            this.paint();
        };

        const rules = contracts.rules.map((r) => option(r.id, r.title, clause.rule));

        return h("select.contract-rule", { "aria-label": "Rule", onchange: chosen }, rules);
    }

    target(clause) {
        if (contracts.rule(clause.rule)?.scope !== "column") {
            return h("span.contract-table", {}, "whole table");
        }

        const chosen = (event) => (clause.column = event.target.value);
        const columns = store.schema.map((c) => option(c.name, c.name, clause.column));

        return h("select.contract-column", { "aria-label": "Column", onchange: chosen }, columns);
    }

    remover(index) {
        const removed = () => {
            this.#clauses.splice(index, 1);
            this.paint();
        };

        const attributes = {
            type: "button",
            title: TEXTS.remove,
            "aria-label": TEXTS.remove,
            onclick: removed,
        };

        return h("button.tool", attributes, icon("x"));
    }

    row(clause, index) {
        const fields = forms.get(clause.rule)?.fields ?? [];
        const params = fields.map((field) => this.input(clause, field));

        return h(
            "li.contract-clause",
            {},
            this.picker(clause, index),
            this.target(clause),
            h("span.contract-params", {}, params),
            this.remover(index),
        );
    }

    paint() {
        const rows = this.#clauses.map((clause, index) => this.row(clause, index));
        const empty = h("li.explore-note", {}, "No rule yet.");

        this.list.replaceChildren(...(rows.length ? rows : [empty]));
    }
}
