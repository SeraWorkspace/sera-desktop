import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { grains } from "../engine/grains.js";
import { tiles } from "../engine/tiles.js";

const WANTS = {
    column: (column) => column.kind === "numeric",
    category: (column) => column.kind === "categorical",
    date: (column) => column.kind === "date",
};

class Input {
    constructor(field, value, schema) {
        this.field = field;
        this.node = this.make(value ?? "", schema);
    }

    options(pairs, value) {
        return [
            ...(this.field.optional ? [h("option", { value: "" }, "None")] : []),
            ...pairs.map(([id, text]) => h("option", { value: id, selected: String(id) === String(value) }, text)),
        ];
    }

    make(value, schema) {
        const { kind, label, choices } = this.field;
        if (kind === "markdown") return h("textarea.tile-text", { rows: 8, value, "aria-label": label });
        if (kind === "text") return h("input", { value, "aria-label": label });
        if (kind === "number") return h("input", { type: "number", min: 1, value, "aria-label": label });
        if (kind === "choice")
            return h(
                "select",
                { "aria-label": label },
                this.options(
                    choices.map((id) => [id, id]),
                    value,
                ),
            );
        if (kind === "grain")
            return h(
                "select",
                { "aria-label": label },
                this.options(
                    grains.all().map((g) => [g.id, g.title]),
                    value || "month",
                ),
            );
        const wanted = WANTS[kind] ?? (() => true);
        const fitting = schema.filter(wanted);
        const listed = fitting.length || kind === "date" ? fitting : schema;
        return h(
            "select",
            { "aria-label": label },
            this.options(
                listed.map((c) => [c.name, c.name]),
                value || (this.field.optional ? "" : listed[0]?.name),
            ),
        );
    }

    get value() {
        const raw = this.node.value;
        return this.field.kind === "number" ? (raw ? Number(raw) : undefined) : raw;
    }
}

export class TileDialog {
    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title");
        this.dataset = h("select", { "aria-label": "Dataset" });
        this.fields = h("div.tile-fields");
        this.status = h("p.dialog-text", { role: "status" });
        this.apply = h("button.tool.primary", { type: "submit" }, "Apply");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.inputs = [];
        this.dialog = h(
            "form.dialog.tile-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Dashboard tile" },
            this.title,
            h("label.field", {}, h("span", {}, "Dataset"), this.dataset),
            this.fields,
            this.status,
            h("div.dialog-actions", {}, this.cancel, this.apply),
        );
        this.root.append(this.dialog);
    }

    async draw(kind, chart) {
        const schema = await call("table.schema", { id: Number(this.dataset.value) });
        this.inputs = kind.fields.map((field) => new Input(field, chart[field.name], schema));
        this.fields.replaceChildren(
            ...this.inputs.map((input) =>
                h(
                    "label.field",
                    { className: `field${input.field.kind === "markdown" ? " wide" : ""}` },
                    h("span", {}, input.field.label),
                    input.node,
                ),
            ),
        );
    }

    settings() {
        return Object.fromEntries(this.inputs.map((input) => [input.field.name, input.value]));
    }

    async ask(id, chart = {}, dataset = store.active) {
        const kind = tiles.get(id);
        if (!kind || dataset === null) return null;
        this.title.textContent = chart.tile ? `Edit the ${kind.title} tile` : `Add a ${kind.title} tile`;
        this.dataset.replaceChildren(
            ...store.datasets.map((d) => h("option", { value: String(d.id), selected: d.id === dataset }, d.name)),
        );
        this.dataset.onchange = () => this.draw(kind, this.settings());
        this.status.textContent = "";
        this.root.hidden = false;
        await this.draw(kind, chart);
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.dialog.onsubmit = (event) => {
                event.preventDefault();
                const settings = this.settings();
                if (!kind.ready(settings)) {
                    this.status.textContent = "Pick the columns this tile needs";
                    return;
                }
                close({ dataset: Number(this.dataset.value), settings });
            };
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => event.key === "Escape" && (event.preventDefault(), close(null));
            (this.inputs[0]?.node ?? this.dataset).focus();
        });
    }
}
