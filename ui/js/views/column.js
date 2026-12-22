import { h } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { count, number } from "../core/format.js";
import { store } from "../core/store.js";
import { finder } from "../commands/find.js";
import { preferences } from "../layout/preferences.js";
import { card } from "./profiles.js";
import { toasts } from "./toast.js";

const SHOWN = 24;
const TITLES = { distribution: "Distribution", statistics: "Statistics", anomalies: "Anomalies", code: "Python code" };

function row(label, value) {
    return h("div.kv", {}, h("span", {}, label), h("strong", {}, value));
}

const day = (ms) => new Date(ms).toISOString().slice(0, 10);

export class ColumnDialog {
    #ticket = 0;

    constructor(root, python) {
        this.root = root;
        this.python = python;
        this.title = h("h2.dialog-title");
        this.body = h("div.column-body");
        this.extra = h("div.column-extra");
        this.dialog = h(
            "div.dialog.column",
            {
                role: "dialog",
                "aria-modal": "true",
                tabIndex: -1,
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            this.title,
            this.body,
            h(
                "div.dialog-actions",
                {},
                this.extra,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    close() {
        this.root.hidden = true;
    }

    async show(section, column) {
        const ticket = ++this.#ticket;
        this.title.textContent = `${TITLES[section]} · ${column.name}`;
        this.dialog.setAttribute("aria-label", this.title.textContent);
        this.body.replaceChildren(h("p.explore-note", {}, "Measuring…"));
        this.extra.replaceChildren();
        this.root.hidden = false;
        this.dialog.focus();
        try {
            const parts = await this[section](column);
            ticket === this.#ticket && this.body.replaceChildren(...[parts].flat().filter(Boolean));
        } catch (error) {
            toasts.error(error);
        }
    }

    spread(column) {
        return call("column.spread", { id: store.active, name: column.name });
    }

    distribution(column) {
        return card(column);
    }

    async statistics(column) {
        const s = await this.spread(column);
        const show = column.kind === "date" ? day : number;
        return [
            row("Values", count(s.count)),
            row("Missing", count(column.nulls)),
            row("Mean", show(s.mean)),
            column.kind === "numeric" && row("Standard deviation", number(s.deviation)),
            row("Minimum", show(s.min)),
            row("First quartile", show(s.quartiles[0])),
            row("Median", show(s.quartiles[1])),
            row("Third quartile", show(s.quartiles[2])),
            row("Maximum", show(s.max)),
            s.sampled < s.count && h("p.explore-note", {}, `Quartiles from ${count(s.sampled)} sampled values`),
        ];
    }

    async anomalies(column) {
        const s = await this.spread(column);
        const [low, high] = s.fences.map(number);
        return [
            h(
                "p.dialog-text",
                {},
                `Values below ${low} or above ${high} lie more than one and a half interquartile ranges outside the middle half of the column.`,
            ),
            row("Outliers", `${count(s.outliers)} · ${((s.outliers / s.count) * 100).toFixed(2)}%`),
            s.outliers > 0 &&
                h(
                    "div.explore-rows",
                    {},
                    s.sample.slice(0, SHOWN).map((at, index) =>
                        h(
                            "button.chip",
                            {
                                type: "button",
                                title: "Show in the table",
                                onclick: () => {
                                    this.close();
                                    finder.show(s.sample, index);
                                },
                            },
                            `#${count(s.origin[index] + 1)}`,
                        ),
                    ),
                ),
        ];
    }

    async code(column) {
        const dialects = await call("column.dialects");
        const text = h("pre.column-code");
        const pick = h(
            "select",
            { "aria-label": "Library", onchange: () => this.write(column, pick.value, text) },
            dialects.map((dialect) => h("option", { value: dialect.id }, dialect.title)),
        );
        const saved = preferences.get("dialect", dialects[0]?.id);
        pick.value = dialects.some((d) => d.id === saved) ? saved : dialects[0]?.id;
        this.extra.replaceChildren(
            pick,
            h(
                "button.tool",
                {
                    type: "button",
                    onclick: () =>
                        navigator.clipboard.writeText(text.textContent).then(() => toasts.show("Copied the code")),
                },
                "Copy",
            ),
            store.live.mode !== "guest" &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        onclick: () => {
                            this.close();
                            this.python.open(text.textContent);
                        },
                    },
                    "Run in Python…",
                ),
        );
        await this.write(column, pick.value, text);
        return text;
    }

    async write(column, dialect, target) {
        preferences.set("dialect", dialect);
        const { code } = await call("column.code", { id: store.active, name: column.name, dialect });
        target.textContent = code;
    }
}
