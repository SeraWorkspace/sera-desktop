import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { operations } from "../process/cleaners.js";

const DELAY = 220;

function described({ cells, rows: [before, after] }) {
    if (before !== after) return `${count(before)} → ${count(after)} rows`;

    return cells === 1 ? "1 cell changes" : `${count(cells)} cells change`;
}

function examples(rows) {
    if (!rows.length) return "";

    const head = h("thead", {}, h("tr", {}, h("th", {}, "Before"), h("th", {}, "After")));

    const row = ([was, now]) => {
        const before = h("td", {}, was || "∅");
        const after = h("td.clean-after", {}, now || "∅");

        return h("tr", {}, before, after);
    };

    const body = rows.map(row);

    return h("table.clean-table", {}, head, h("tbody", {}, body));
}

export class CleanDialog {
    #timer = 0;
    #asked = 0;
    #picked = 0;

    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title");

        this.list = h("div.clean-operations", {
            role: "tablist",
            "aria-label": "Cleaning steps",
            "aria-orientation": "vertical",
        });

        this.heading = h("h3.clean-heading");
        this.note = h("p.clean-note");
        this.fields = h("div.clean-fields");
        this.effect = h("p.clean-effect", { role: "status" });
        this.examples = h("div.clean-examples");
        this.apply = h("button.tool.primary", { type: "submit" }, "Apply");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");

        const main = h(
            "section.clean-main",
            { role: "tabpanel" },
            this.heading,
            this.note,
            this.fields,
            h("div.clean-preview", {}, this.effect, this.examples),
        );

        this.dialog = h(
            "form.dialog.clean-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Clean a column" },
            this.title,
            h("div.clean-body", {}, this.list, main),
            h("div.dialog-actions", {}, h("span.spacer"), this.cancel, this.apply),
        );

        this.root.append(this.dialog);
    }

    async pick(operation) {
        const picked = ++this.#picked;

        clearTimeout(this.#timer);
        this.#asked += 1;
        this.apply.disabled = true;

        const suggested = await this.context.suggest(operation.id).catch(() => ({}));
        if (picked !== this.#picked) return;

        this.operation = operation;
        this.state = operation.start(suggested);

        this.draw();
        this.refresh();
    }

    change(patch, redraw = true) {
        this.state = { ...this.state, ...patch };
        redraw && this.draw();

        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.refresh(), DELAY);
    }

    tab(operation) {
        const on = operation === this.operation;

        return h(
            "button.clean-operation",
            {
                type: "button",
                role: "tab",
                className: `clean-operation${on ? " on" : ""}`,
                "aria-selected": String(on),
                onclick: () => this.pick(operation),
            },
            operation.title,
        );
    }

    draw() {
        const operation = this.operation;
        const change = (patch, redraw) => this.change(patch, redraw);
        const fields = [operation.render(this.state, change, this.context)];

        this.list.replaceChildren(...this.offered.map((op) => this.tab(op)));
        this.heading.textContent = operation.title;
        this.note.textContent = operation.note;
        this.fields.replaceChildren(...fields.flat(3).filter(Boolean));
    }

    async refresh() {
        const asked = ++this.#asked;
        const step = this.operation.step(this.state, this.context.column);
        const failed = (error) => ({ fault: String(error?.message ?? error) });

        const result = await this.context.preview(step).catch(failed);
        if (asked !== this.#asked) return;

        this.result = result;
        this.show(result);
    }

    show(result) {
        if (result.fault) {
            this.effect.className = "clean-effect bad";
            this.effect.replaceChildren(icon("alert"), result.fault);
            this.examples.replaceChildren();
            this.apply.disabled = true;

            return;
        }

        const [before, after] = result.rows;

        this.effect.className = "clean-effect";
        this.effect.textContent = described(result);
        this.apply.disabled = before === after && result.cells === 0;
        this.examples.replaceChildren(examples(result.examples));
    }

    open(context) {
        this.context = context;
        this.offered = operations.all().filter((op) => op.fits(context.kind));
        this.title.textContent = `Clean ${context.column}`;
        this.list.replaceChildren();
        this.fields.replaceChildren();
        this.root.hidden = false;

        const first = this.offered.find((op) => op.operator === context.start);
        this.pick(first ?? this.offered[0]);
    }

    ask(context) {
        this.open(context);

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
                if (this.apply.disabled) return;

                finish(this.operation.step(this.state, context.column));
            };

            this.cancel.onclick = () => finish(null);

            this.dialog.onkeydown = (event) => {
                if (event.key === "Escape") finish(null);
            };
        });
    }
}
