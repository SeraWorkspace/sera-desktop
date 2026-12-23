import { h, icon } from "../core/dom.js";

const BOUNDS = {
    above: ["value"],
    below: ["value"],
    between: ["value", "to"],
    top: ["value"],
    bottom: ["value"],
    equals: ["text"],
    contains: ["text"],
};
const TONED = new Set(["above", "below", "between", "top", "bottom", "equals", "contains", "empty"]);
const TONES = { ok: "Green", warn: "Amber", bad: "Red", accent: "Accent" };
const LABELS = { value: "Value", to: "And", text: "Text" };

class RuleRow {
    constructor(rule, catalog, remove, change) {
        this.rule = { ...rule };
        this.catalog = catalog;
        this.remove = remove;
        this.change = change;
    }

    field(name) {
        const numeric = name !== "text";
        const node = h("input", {
            type: numeric ? "number" : "text",
            step: "any",
            value: this.rule[name] ?? "",
            "aria-label": LABELS[name],
            placeholder: name === "value" && ["top", "bottom"].includes(this.rule.kind) ? "10" : "",
        });
        node.oninput = () => {
            this.rule[name] = numeric ? (node.value === "" ? undefined : Number(node.value)) : node.value;
            this.change();
        };
        return h("label.paint-bound", {}, h("span", {}, LABELS[name]), node);
    }

    render() {
        const kind = h(
            "select",
            { "aria-label": "Rule" },
            this.catalog.kinds.map((k) => h("option", { value: k.id, selected: k.id === this.rule.kind }, k.title)),
        );
        kind.onchange = () => {
            this.rule = { kind: kind.value, tone: this.rule.tone };
            this.change(true);
        };
        const tone = h(
            "select",
            { "aria-label": "Colour" },
            this.catalog.tones.map((t) =>
                h("option", { value: t, selected: t === (this.rule.tone || "accent") }, TONES[t] ?? t),
            ),
        );
        const swatch = h("span.paint-swatch", { className: `paint-swatch tone-${tone.value}` });
        tone.onchange = () => {
            this.rule.tone = tone.value;
            swatch.className = `paint-swatch tone-${tone.value}`;
            this.change();
        };
        return h(
            "div.paint-rule",
            { role: "listitem" },
            kind,
            ...(BOUNDS[this.rule.kind] ?? []).map((name) => this.field(name)),
            TONED.has(this.rule.kind) && swatch,
            TONED.has(this.rule.kind) && tone,
            h(
                "button.icon-button",
                { type: "button", title: "Remove this rule", "aria-label": "Remove this rule", onclick: this.remove },
                icon("x"),
            ),
        );
    }
}

export class PaintDialog {
    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title");
        this.list = h("div.paint-rules", { role: "list", "aria-label": "Rules" });
        this.status = h("p.dialog-text", { role: "status" });
        this.apply = h("button.tool.primary", { type: "submit" }, "Apply");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.clear = h("button.tool", { type: "button" }, "Clear all");
        this.rows = [];
        this.dialog = h(
            "form.dialog.paint-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Conditional formatting" },
            this.title,
            h(
                "p.dialog-text",
                {},
                "Rules colour the cells of this column in the grid. The first rule that sets a colour wins; scales and bars add to it.",
            ),
            this.list,
            h(
                "button.link",
                { type: "button", onclick: () => this.add({ kind: "scale" }) },
                icon("plus"),
                "Add a rule",
            ),
            this.status,
            h("div.dialog-actions", {}, this.clear, h("span.spacer"), this.cancel, this.apply),
        );
        this.root.append(this.dialog);
    }

    add(rule) {
        const row = new RuleRow(
            rule,
            this.catalog,
            () => {
                this.rows = this.rows.filter((r) => r !== row);
                this.draw();
            },
            (redraw) => redraw && this.draw(),
        );
        this.rows.push(row);
        this.draw();
    }

    draw() {
        this.list.replaceChildren(
            ...(this.rows.length
                ? this.rows.map((row) => row.render())
                : [h("p.empty", {}, "No rules yet. Add a colour scale, a data bar or a threshold.")]),
        );
    }

    ask(column, rules, catalog, save) {
        this.catalog = catalog;
        this.title.textContent = `Conditional formatting of ${column}`;
        this.rows = [];
        rules.forEach((rule) => this.add(rule));
        this.draw();
        this.status.textContent = "";
        this.root.hidden = false;
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.clear.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            const keep = async (rules) => {
                try {
                    await save(rules);
                    close(rules);
                } catch (error) {
                    this.status.textContent = String(error?.message ?? error);
                }
            };
            this.dialog.onsubmit = (event) => {
                event.preventDefault();
                keep(this.rows.map((row) => row.rule));
            };
            this.clear.onclick = () => keep([]);
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => event.key === "Escape" && (event.preventDefault(), close(null));
            (this.list.querySelector("select") ?? this.apply).focus();
        });
    }
}
