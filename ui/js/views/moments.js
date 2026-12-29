import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { Registry } from "../core/registry.js";
import { time } from "../commands/timeline.js";

const STAMP = { dateStyle: "short", timeStyle: "medium" };

const SIGNS = { same: " ", added: "+", removed: "−" };

const SAME_CODE = "The code is the same in both moments.";

const when = (ms) => new Date(ms).toLocaleString(undefined, STAMP);

const titled = (change) => (change.dataset ? `${change.title} · ${change.dataset}` : change.title);

const setting = (path) => path.replace(/^\//, "").replaceAll("/", " › ");

const shape = (size) => (size ? `${count(size[0])} × ${size[1]}` : "—");

function shown(value) {
    if (value === null || value === undefined) return "—";

    return typeof value === "string" ? value : JSON.stringify(value);
}

class MomentTab {
    constructor(id, title) {
        this.id = id;
        this.title = title;
    }

    body() {
        return h("p.empty");
    }
}

class ChartTab extends MomentTab {
    row(field) {
        return h(
            "tr",
            {},
            h("td", { translate: "no" }, setting(field.path)),
            h("td.removed", { translate: "no" }, shown(field.before)),
            h("td.added", { translate: "no" }, shown(field.after)),
        );
    }

    body(report) {
        if (!report.chart.length) return h("p.empty", {}, "The chart is the same in both moments.");

        const [before, after] = report.labels;
        const head = h("tr", {}, h("th", {}, "Setting"), h("th", {}, before), h("th", {}, after));
        const rows = report.chart.map((field) => this.row(field));

        return h("table.moments-fields", {}, h("thead", {}, head), h("tbody", {}, rows));
    }
}

class CodeTab extends MomentTab {
    line([kind, text]) {
        return h(`span.line.${kind}`, {}, `${SIGNS[kind]} ${text}\n`);
    }

    body(report) {
        const changed = report.code.filter(([kind]) => kind !== "same").length;
        const note = changed ? `${count(changed)} lines differ` : SAME_CODE;
        const lines = report.code.map((line) => this.line(line));

        return h(
            "div.moments-code",
            {},
            h("p.moments-note", {}, note),
            h("pre.moments-lines", { translate: "no" }, lines),
        );
    }
}

class DataTab extends MomentTab {
    constructor(id, title, dialog) {
        super(id, title);
        this.dialog = dialog;
    }

    item(data) {
        const status = data.same ? "Same data" : "Data changed";
        const compare = h(
            "button.tool",
            {
                type: "button",
                disabled: !data.before || !data.after,
                onclick: () => this.dialog.data(data.index),
            },
            "Compare data",
        );

        return h(
            "li",
            { className: data.same ? "same" : "changed" },
            h("strong", {}, data.name ?? "—"),
            h("span", {}, `${shape(data.before)} → ${shape(data.after)}`),
            h("span.chip", {}, status),
            compare,
        );
    }

    body(report) {
        return h(
            "ul.moments-data",
            {},
            report.data.map((data) => this.item(data)),
        );
    }
}

export class MomentsDialog {
    #report = null;
    #tab = "chart";

    constructor(root) {
        this.root = root;
        this.tabs = new Registry();

        this.tabs.register(new ChartTab("chart", "Chart"));
        this.tabs.register(new CodeTab("code", "Code"));
        this.tabs.register(new DataTab("data", "Data", this));

        this.before = h("select", { "aria-label": "Before", onchange: () => this.run() });
        this.after = h("select", { "aria-label": "After", onchange: () => this.run() });
        this.summary = h("div.moments-summary", { "aria-live": "polite" });
        this.strip = h(
            "div.diff-tabs",
            { role: "tablist" },
            this.tabs.all().map((tab) => this.chip(tab)),
        );
        this.body = h("div.moments-body");

        this.dialog = h(
            "div.dialog.moments",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Compare moments",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Compare moments"),
            this.sides(),
            this.summary,
            this.strip,
            this.body,
            this.footer(),
        );

        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    chip(tab) {
        const attributes = {
            type: "button",
            role: "tab",
            dataset: { tab: tab.id },
            onclick: () => this.tab(tab.id),
        };

        return h("button.chip", attributes, tab.title);
    }

    sides() {
        const swap = h(
            "button.icon-button",
            {
                type: "button",
                title: "Swap",
                "aria-label": "Swap before and after",
                onclick: () => this.swap(),
            },
            icon("swap"),
        );

        return h(
            "div.moments-sides",
            {},
            h("label.field", {}, h("span", {}, "before"), this.before),
            swap,
            h("label.field", {}, h("span", {}, "after"), this.after),
        );
    }

    footer() {
        const close = h("button.tool", { type: "button", onclick: () => this.close() }, "Close");

        return h("div.dialog-actions", {}, close);
    }

    option(moment, wanted) {
        const parts = [time.label(moment), when(moment.at), moment.branch, moment.head && "now"];
        const text = parts.filter(Boolean).join(" · ");

        return h("option", { value: moment.id, selected: moment.id === wanted.id }, text);
    }

    options(select, wanted) {
        const newest = [...time.moments].reverse();

        select.replaceChildren(...newest.map((moment) => this.option(moment, wanted)));
    }

    async open(before, after) {
        this.options(this.before, before);
        this.options(this.after, after);

        this.root.hidden = false;
        this.before.focus();

        await this.run();
    }

    close() {
        this.root.hidden = true;
    }

    swap() {
        [this.before.value, this.after.value] = [this.after.value, this.before.value];

        this.run();
    }

    data(index) {
        const [before, after] = [this.before.value, this.after.value].map((id) => time.find(id));

        this.close();
        time.diff(before, after, index);
    }

    failed(error) {
        const text = String(error?.message ?? error);

        this.summary.replaceChildren(h("span.diff-status.bad", {}, text));

        return null;
    }

    summarize(report) {
        if (!report.changes.length) {
            return h("span.diff-status", {}, "These two moments hold the same project");
        }

        const chips = report.changes.map((change) => h("li.chip", {}, titled(change)));

        return h("ul.timeline-changes", { "aria-label": "What changed" }, chips);
    }

    async run() {
        this.summary.replaceChildren(h("span.diff-status", {}, "Comparing…"));

        const args = {
            ...time.args,
            before: this.before.value,
            after: this.after.value,
        };
        const report = await call("timeline.compare", args).catch((error) => this.failed(error));

        if (!report) return;

        this.#report = report;
        this.summary.replaceChildren(this.summarize(report));
        this.tab(this.#tab);
    }

    tab(id) {
        this.#tab = id;

        this.strip.querySelectorAll("[role=tab]").forEach((chip) => {
            const on = chip.dataset.tab === id;

            chip.classList.toggle("on", on);
            chip.setAttribute("aria-selected", on);
        });

        this.#report && this.body.replaceChildren(this.tabs.get(id).body(this.#report));
    }
}
