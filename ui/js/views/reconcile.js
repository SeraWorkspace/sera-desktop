import { reconciliation } from "../commands/reconcile.js";
import { h, icon } from "../core/dom.js";
import { count, plural } from "../core/format.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { decorate } from "../engine/methods.js";
import { Theme } from "../engine/themes.js";
import { toasts } from "./toast.js";

const CHART = { height: 230, legend_position: "top" };
const WIDTH = 1040;
const DRAWN = 12;
const WAIT = 250;
const NONE = "";
const PLACES = ["left", "right"];
const PARTS = 3;

const exact = new Intl.NumberFormat(undefined, { maximumFractionDigits: 6 });

const TABS = [
    ["totals", "Totals"],
    ["differs", "Different values"],
    ["left", "Only on the left"],
    ["right", "Only on the right"],
];

const CHIPS = [
    ["ok", "totals", (r) => r.agreed, (n) => `${plural(n, "key")} agree`],
    ["warn", "differs", (r) => r.differs.count, (n) => `${plural(n, "key")} differ`],
    ["bad", "left", (r) => r.left.count, (n) => `${count(n)} only on the left`],
    ["bad", "right", (r) => r.right.count, (n) => `${count(n)} only on the right`],
];

const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

const frame = (background) => `<style>html,body{margin:0;height:100%;overflow:hidden;background:${background}}</style>`;

const look = () =>
    new Theme({
        values: {
            palette: [token("--chart-mark"), token("--chart-focus")],
            background: token("--raised"),
        },
    }).calls();

const cause = (error) => String(error?.message ?? error);

class PairList {
    constructor({ title, add, changed, pool }) {
        this.title = title;
        this.changed = changed;
        this.pool = pool;
        this.pairs = [];
        this.list = h("div.reconcile-pairs", { role: "list", "aria-label": title });

        this.element = h(
            "div.reconcile-group",
            {},
            h("div.section-title", {}, title),
            this.list,
            h("button.link", { type: "button", onclick: () => this.add() }, icon("plus"), add),
        );
    }

    set(pairs) {
        this.pairs = pairs.map((pair) => [...pair]);
        this.draw();
    }

    add() {
        const [left, right] = this.pool();
        const used = new Set(this.pairs.map(([name]) => name));
        const free = left.find((name) => !used.has(name)) ?? left[0];

        if (!free || !right.length) {
            return toasts.show("There is no column of this type on both sides", "error");
        }

        this.pairs.push([free, right.includes(free) ? free : right[0]]);
        this.draw();
        this.changed();
    }

    remove(at) {
        this.pairs.splice(at, 1);
        this.draw();
        this.changed();
    }

    select(at, side) {
        const label = `${this.title}, ${side ? "right" : "left"} column`;
        const picked = this.pairs[at][side];
        const option = (name) => h("option", { value: name, selected: name === picked }, name);
        const change = (event) => {
            this.pairs[at][side] = event.target.value;
            this.changed();
        };

        return h("select", { "aria-label": label, onchange: change }, this.pool()[side].map(option));
    }

    row(at) {
        const remove = {
            type: "button",
            title: "Remove",
            "aria-label": `Remove ${this.pairs[at][0]}`,
            onclick: () => this.remove(at),
        };

        return h(
            "div.reconcile-pair",
            { role: "listitem" },
            this.select(at, 0),
            h("span", { "aria-hidden": "true" }, "="),
            this.select(at, 1),
            h("button.icon-button", remove, icon("x")),
        );
    }

    draw() {
        this.list.replaceChildren(...this.pairs.map((_, at) => this.row(at)));
    }
}

export class ReconcileDialog {
    #report = null;
    #tab = "totals";
    #ticket = 0;
    #timer = 0;

    constructor(root) {
        this.root = root;
        this.columns = [[], []];
        this.numbers = [[], []];

        const run = () => this.run();
        const pick = () => this.pick();
        const later = () => this.later();
        const number = { type: "number", min: "0", step: "any", value: "0", oninput: later };

        this.left = h("select", { "aria-label": "Left source", onchange: pick });
        this.right = h("select", { "aria-label": "Right source", onchange: pick });
        this.keys = new PairList({
            title: "Match rows by",
            add: "Add a key",
            changed: run,
            pool: () => this.columns,
        });
        this.values = new PairList({
            title: "Compare the totals of",
            add: "Add a value",
            changed: run,
            pool: () => this.numbers,
        });
        this.by = [0, 1].map((side) => {
            const label = `Totals per, ${side ? "right" : "left"} column`;

            return h("select", { "aria-label": label, onchange: () => this.split(side) });
        });
        this.amount = h("input", { ...number, "aria-label": "Tolerance as an amount" });
        this.percent = h("input", { ...number, "aria-label": "Tolerance in percent" });
        this.trim = h("input", { type: "checkbox", checked: true, onchange: run });
        this.fold = h("input", { type: "checkbox", checked: true, onchange: run });
        this.summary = h("div.diff-summary", { role: "status" });
        this.tabs = h("div.diff-tabs", { role: "tablist" }, TABS.map(this.chip, this));
        this.body = h("div.diff-body");

        this.export = this.action("Export to Excel…", () => reconciliation.export(this.sides, this.plan));
        this.save = this.action("Open the mismatches", () => this.keep());

        this.root.append(this.layout());
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    chip([id, title]) {
        const attributes = {
            type: "button",
            role: "tab",
            dataset: { tab: id },
            onclick: () => this.tab(id),
        };

        return h("button.chip", attributes, title);
    }

    action(title, work) {
        const run = () => work().catch((error) => toasts.error(error));

        return h("button.tool", { type: "button", disabled: true, onclick: run }, title);
    }

    field(title, ...controls) {
        return h("div.field", {}, h("span", {}, title), h("div.reconcile-controls", {}, controls));
    }

    check(input, title) {
        return h("label.combine-check", {}, input, title);
    }

    layout() {
        const swap = {
            type: "button",
            title: "Swap",
            "aria-label": "Swap left and right",
            onclick: () => this.swap(),
        };
        const box = {
            role: "dialog",
            "aria-modal": "true",
            "aria-label": "Reconcile two sources",
            onkeydown: (e) => e.key === "Escape" && this.close(),
        };

        return h(
            "div.dialog.reconcile",
            box,
            h("h2.dialog-title", {}, "Reconcile two sources"),
            h(
                "div.reconcile-sides",
                {},
                h("label.field", {}, h("span", {}, "left"), this.left),
                h("button.icon-button", swap, icon("swap")),
                h("label.field", {}, h("span", {}, "right"), this.right),
            ),
            h("div.reconcile-plan", {}, this.keys.element, this.values.element, this.settings()),
            this.summary,
            this.tabs,
            this.body,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.save,
                this.export,
            ),
        );
    }

    settings() {
        return h(
            "div.reconcile-group",
            {},
            this.field("totals per", ...this.by),
            this.field("tolerance", this.amount, h("span", {}, "or"), this.percent, h("span", {}, "%")),
            this.check(this.trim, "Ignore spaces around keys"),
            this.check(this.fold, "Ignore case"),
        );
    }

    get sides() {
        return { left: Number(this.left.value), right: Number(this.right.value) };
    }

    get plan() {
        const [left, right] = this.by.map((select) => select.value);

        return {
            keys: this.keys.pairs,
            values: this.values.pairs,
            by: left && right ? [left, right] : null,
            tolerance: {
                amount: Number(this.amount.value || 0),
                percent: Number(this.percent.value || 0),
            },
            trim: this.trim.checked,
            fold: this.fold.checked,
        };
    }

    options(select, picked) {
        const option = (d) => h("option", { value: d.id, selected: d.id === picked }, d.name);

        select.replaceChildren(...store.datasets.map(option));
    }

    async open(left, right) {
        this.options(this.left, left);
        this.options(this.right, right);
        this.#tab = "totals";
        this.root.hidden = false;
        this.left.focus();

        await this.pick();
    }

    close() {
        this.#ticket += 1;
        this.root.hidden = true;
    }

    swap() {
        [this.left.value, this.right.value] = [this.right.value, this.left.value];

        return this.pick();
    }

    split(side) {
        const other = 1 - side;
        const name = this.by[side].value;

        if (!name) this.by[other].value = NONE;
        if (name && this.columns[other].includes(name)) this.by[other].value = name;

        return this.run();
    }

    dimension(by) {
        this.by.forEach((select, side) => {
            const option = (name) => h("option", { value: name, selected: name === by?.[side] }, name);

            select.replaceChildren(h("option", { value: NONE }, "nothing"), ...this.columns[side].map(option));
        });
    }

    async pick() {
        const ticket = ++this.#ticket;
        const found = await reconciliation.suggest(this.sides).catch((error) => this.refuse(error));

        if (!found || ticket !== this.#ticket) return;

        this.columns = found.columns;
        this.numbers = found.numbers;
        this.keys.set(found.suggestion.keys);
        this.values.set(found.suggestion.values);
        this.dimension(found.suggestion.by);

        await this.run();
    }

    later() {
        clearTimeout(this.#timer);

        this.#timer = setTimeout(() => this.run(), WAIT);
    }

    refuse(error) {
        this.#report = null;
        this.enable(false);
        this.summary.replaceChildren(h("span.diff-status.bad", { role: "alert" }, cause(error)));
        this.body.replaceChildren();

        return null;
    }

    enable(on) {
        this.export.disabled = !on;
        this.save.disabled = !on;
    }

    async run() {
        const ticket = ++this.#ticket;

        this.summary.replaceChildren(h("span.diff-status", {}, "Comparing…"));

        const found = await reconciliation.run(this.sides, this.plan).then(
            (report) => ({ report }),
            (error) => ({ error }),
        );

        if (ticket !== this.#ticket) return;
        if (found.error) return this.refuse(found.error);

        this.#report = found.report;
        this.enable(true);
        this.summarize(found.report);
        this.tab(this.#tab);
    }

    async keep() {
        await reconciliation.save(this.sides, this.plan);
        this.close();
    }

    warnings({ sides }) {
        const missing = sides
            .filter((side) => side.unkeyed)
            .map((side) => `${plural(side.unkeyed, "row")} of ${side.name} without a key`);
        const repeated = sides
            .filter((side) => side.repeated)
            .map((side) => `${plural(side.repeated, "key")} of ${side.name} on several rows, added up`);

        const empty = sides.flatMap((side, at) =>
            side.empty
                .filter(({ count }) => count)
                .map(({ column, count }) => {
                    return `${plural(count, "empty value")} in ${column} on the ${PLACES[at]}, counted as 0`;
                }),
        );

        return [...missing, ...repeated, ...empty];
    }

    summarize(report) {
        const chips = CHIPS.map(([tone, tab, measure, label]) => {
            const n = measure(report);
            const className = `diff-chip ${n ? tone : "none"}`;

            return h("button.diff-chip", { type: "button", className, onclick: () => this.tab(tab) }, label(n));
        });

        this.summary.replaceChildren(
            ...chips,
            h("span.diff-shape", {}, `${exact.format(Math.round(report.took))} ms`),
            ...this.warnings(report).map((text) => h("p.reconcile-note", {}, text)),
        );
    }

    tab(id) {
        this.#tab = id;

        [...this.tabs.children].forEach((chip) => {
            const on = chip.dataset.tab === id;

            chip.classList.toggle("on", on);
            chip.setAttribute("aria-selected", on);
        });

        const report = this.#report;

        if (!report) return;

        const nodes = id === "totals" ? this.totals(report) : this.rows(report[id], report.totals.length);

        this.body.replaceChildren(...nodes.filter(Boolean));
    }

    table(head, rows) {
        return h(
            "div.diff-table",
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
                        head.map((name) => h("th", {}, name)),
                    ),
                ),
                h("tbody", {}, rows),
            ),
        );
    }

    more(shown, total) {
        return total > shown && h("p.diff-more", {}, `Showing ${count(shown)} of ${count(total)}.`);
    }

    rows(found, values) {
        if (!found.count) return [h("p.empty", {}, "Nothing here: both sources agree on this point.")];

        const numbered = found.columns.length - values * PARTS;

        const cell = (text, at) =>
            at < numbered || !text
                ? h("td", { translate: "no", className: at < numbered ? "" : "reconcile-number" }, text || "∅")
                : h("td.reconcile-number", { translate: "no" }, exact.format(Number(text)));

        const row = (cells) => h("tr", {}, cells.map(cell).slice(1));

        return [this.table(found.columns.slice(1), found.rows.map(row)), this.more(found.rows.length, found.count)];
    }

    total(total, whole = false) {
        const tone = total.agrees ? "ok" : "bad";
        const number = (value) => h("td.reconcile-number", {}, exact.format(value));

        return h(
            "tr",
            { className: whole ? "reconcile-whole" : "" },
            h("td", { translate: "no" }, total.label),
            number(total.left),
            number(total.right),
            h("td", { className: `reconcile-number ${tone}` }, exact.format(total.gap)),
        );
    }

    totals(report) {
        if (!report.totals.length) {
            return [h("p.empty", {}, "Add a value to compare totals. Keys alone tell what is missing on each side.")];
        }

        const names = report.sides.map((side) => side.name);
        const head = (title) => [title, ...names, "difference"];
        const sections = report.totals.flatMap((total, at) => {
            const group = report.groups[at];

            if (!group) return [];

            const rows = group.parts.map((part) => this.total(part));

            return [
                this.chart(total.label, group.parts, names),
                this.table(head(total.label), rows),
                this.more(group.parts.length, group.count),
            ];
        });

        return [
            this.table(
                head("all rows"),
                report.totals.map((total) => this.total(total, true)),
            ),
            ...sections,
        ];
    }

    chart(title, parts, names) {
        const shown = parts.slice(0, DRAWN);
        const figure = h("figure.reconcile-chart");
        const drawn = engine.render("bar", {
            title,
            labels: shown.map((part) => part.label),
            series: [shown.map((part) => part.left), shown.map((part) => part.right)],
            series_names: names,
            variant: "grouped",
            width: Math.round(this.body.clientWidth || WIDTH),
            ...CHART,
        });

        drawn
            .then((html) => {
                const page = h("iframe", { title, sandbox: "allow-scripts" });

                page.srcdoc = frame(token("--raised")) + decorate(html, look());
                figure.append(page);
            })
            .catch((error) => figure.append(h("p.empty", {}, `The chart could not be drawn: ${cause(error)}`)));

        return figure;
    }
}
