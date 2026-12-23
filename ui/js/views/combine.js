import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { count, plural } from "../core/format.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { decorate } from "../engine/methods.js";
import { Theme } from "../engine/themes.js";

const CHART = { width: 640, height: 190 };
const token = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
const frame = (background) => `<style>html,body{margin:0;height:100%;overflow:hidden;background:${background}}</style>`;
const style = () =>
    new Theme({
        values: { palette: [token("--chart-mark"), token("--chart-focus")], background: token("--surface") },
    }).calls();

class Figure {
    constructor(label, value, tone = "", open = null) {
        this.label = label;
        this.value = value;
        this.tone = tone;
        this.open = open;
    }

    render() {
        return h(
            "div.combine-figure",
            { className: `combine-figure${this.tone ? ` ${this.tone}` : ""}` },
            h("span.combine-value", {}, count(this.value)),
            h("span.combine-label", {}, this.label),
            this.open &&
                this.value > 0 &&
                h("button.link", { type: "button", onclick: this.open }, icon("table"), "Open these rows"),
        );
    }
}

export class CombineDialog {
    constructor(root) {
        this.root = root;
        this.other = h("select", { "aria-label": "Other dataset" });
        this.how = h("select", { "aria-label": "Join" });
        this.keys = h("div.combine-keys", { role: "list", "aria-label": "Keys" });
        this.trim = h("input", { type: "checkbox" });
        this.fold = h("input", { type: "checkbox" });
        this.figures = h("div.combine-figures", { role: "status" });
        this.chart = h("div.combine-chart");
        this.status = h("p.dialog-text.combine-status", { role: "status" });
        this.apply = h("button.tool.primary", { type: "submit" }, "Apply");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.pairs = [];
        this.columns = { left: [], right: [] };
        this.other.onchange = () => this.pick();
        [this.how, this.trim, this.fold].forEach((node) => (node.onchange = () => this.preview()));
        this.dialog = h(
            "form.dialog.combine",
            { role: "dialog", "aria-modal": "true", "aria-label": "Combine datasets" },
            h("h2.dialog-title", {}, "Combine datasets"),
            h(
                "div.combine-sides",
                {},
                h("label.field", {}, h("span", {}, "With"), this.other),
                h("label.field", {}, h("span", {}, "Join"), this.how),
            ),
            h("div.section-title", {}, "Keys"),
            this.keys,
            h(
                "div.combine-options",
                {},
                h("button.link", { type: "button", onclick: () => this.add() }, icon("plus"), "Add a key"),
                h("label.combine-check", {}, this.trim, "Ignore spaces around keys"),
                h("label.combine-check", {}, this.fold, "Ignore case"),
            ),
            h("div.section-title", {}, "Before applying"),
            this.figures,
            this.chart,
            this.status,
            h("div.dialog-actions", {}, this.cancel, this.apply),
        );
        this.root.append(this.dialog);
    }

    args() {
        return {
            id: store.active,
            other: Number(this.other.value),
            left: this.pairs.map((p) => p[0]),
            right: this.pairs.map((p) => p[1]),
            how: this.how.value,
            trim: this.trim.checked,
            fold: this.fold.checked,
        };
    }

    guess() {
        const right = new Set(this.columns.right);
        const shared = this.columns.left.find((name) => right.has(name));
        return [shared ?? this.columns.left[0] ?? "", shared ?? this.columns.right[0] ?? ""];
    }

    add() {
        this.pairs.push(this.guess());
        this.draw();
        this.preview();
    }

    remove(at) {
        this.pairs.splice(at, 1);
        this.draw();
        this.preview();
    }

    select(side, at, label) {
        const node = h(
            "select",
            { "aria-label": label },
            this.columns[side].map((name) =>
                h("option", { value: name, selected: this.pairs[at][side === "left" ? 0 : 1] === name }, name),
            ),
        );
        node.onchange = () => {
            this.pairs[at][side === "left" ? 0 : 1] = node.value;
            this.preview();
        };
        return node;
    }

    draw() {
        this.keys.replaceChildren(
            ...this.pairs.map((_, at) =>
                h(
                    "div.combine-key",
                    { role: "listitem" },
                    this.select("left", at, "Column of this dataset"),
                    h("span.combine-equals", { "aria-hidden": "true" }, "="),
                    this.select("right", at, "Column of the other dataset"),
                    h(
                        "button.icon-button",
                        {
                            type: "button",
                            "aria-label": "Remove this key",
                            disabled: this.pairs.length < 2,
                            onclick: () => this.remove(at),
                        },
                        icon("x"),
                    ),
                ),
            ),
        );
    }

    async pick() {
        const schema = await call("table.schema", { id: Number(this.other.value) });
        this.columns.right = schema.map((c) => c.name);
        this.pairs = [this.guess()];
        this.draw();
        await this.preview();
    }

    unmatched(side) {
        return async () => {
            const made = await call("combine.unmatched", { ...this.args(), side });
            this.close?.({ dataset: made.dataset, side });
        };
    }

    async preview() {
        const asked = JSON.stringify(this.args());
        this.asked = asked;
        try {
            const found = await call("combine.preview", this.args());
            if (this.asked !== asked) return;
            this.status.textContent = "";
            this.apply.disabled = false;
            this.show(found);
        } catch (error) {
            if (this.asked !== asked) return;
            this.status.textContent = String(error?.message ?? error);
            this.apply.disabled = true;
            this.figures.replaceChildren();
            this.chart.replaceChildren();
        }
    }

    show(found) {
        const other = this.other.selectedOptions[0]?.textContent ?? "";
        this.figures.replaceChildren(
            ...[
                new Figure(`of ${count(found.leftRows)} rows here have a match`, found.matchedLeft, "ok"),
                new Figure("rows here without a match", found.unmatchedLeft, "warn", this.unmatched("left")),
                new Figure(`rows of ${other} without a match`, found.unmatchedRight, "warn", this.unmatched("right")),
                new Figure(
                    `repeated keys in ${other}, adding ${plural(found.fannedRows, "row")}`,
                    found.duplicatedKeys,
                    found.duplicatedKeys ? "bad" : "",
                ),
                new Figure("rows in the result", found.rows),
            ].map((figure) => figure.render()),
        );
        const title = "Share of rows with a match (%)";
        const share = (part, whole) => Number(((part / (whole || 1)) * 100).toFixed(1));
        engine
            .render("bar", {
                title,
                labels: [store.dataset?.name ?? "This dataset", other],
                series: [
                    [share(found.matchedLeft, found.leftRows), share(found.matchedRight, found.rightRows)],
                    [share(found.unmatchedLeft, found.leftRows), share(found.unmatchedRight, found.rightRows)],
                ],
                series_names: ["Matched", "Without a match"],
                variant: "stacked",
                ...CHART,
            })
            .then((html) => {
                const chart = h("iframe", { title, sandbox: "allow-scripts" });
                chart.srcdoc = frame(token("--surface")) + decorate(html, style());
                this.chart.replaceChildren(chart);
            })
            .catch(() => this.chart.replaceChildren());
    }

    async ask() {
        const others = store.datasets.filter((d) => d.id !== store.active);
        if (!others.length) throw new Error("Open a second dataset to combine it with this one");
        const [joins, schema] = await Promise.all([call("combine.joins"), call("table.schema", { id: store.active })]);
        this.columns.left = schema.map((c) => c.name);
        this.how.replaceChildren(...joins.map((j) => h("option", { value: j.id }, j.title)));
        this.other.replaceChildren(...others.map((d) => h("option", { value: String(d.id) }, d.name)));
        this.trim.checked = this.fold.checked = false;
        this.status.textContent = "";
        this.root.hidden = false;
        await this.pick();
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.close = this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.close = close;
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                try {
                    close(await call("combine.join", this.args()));
                } catch (error) {
                    this.status.textContent = String(error?.message ?? error);
                }
            };
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => event.key === "Escape" && (event.preventDefault(), close(null));
            this.other.focus();
        });
    }
}
