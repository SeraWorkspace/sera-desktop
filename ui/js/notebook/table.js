import { h } from "../core/dom.js";
import { count } from "../core/format.js";

export const TABLE = "application/vnd.sera.table+json";

const PAGE = 20;
const NUMERIC = /int|float|decimal|double|f32|f64|i8|i16|i32|i64|u8|u16|u32|u64/i;
const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

const ORDERS = [
    [null, "none"],
    [false, "ascending"],
    [true, "descending"],
];

const compare = (a, b) => {
    if (a === b) return 0;
    if (a === null) return 1;
    if (b === null) return -1;
    return typeof a === "number" && typeof b === "number" ? a - b : collator.compare(String(a), String(b));
};

export class TablePreview {
    #sort = null;
    #descending = null;
    #filter = "";
    #page = 0;

    constructor(payload) {
        this.columns = payload.columns ?? [];
        this.types = payload.types ?? [];
        this.all = payload.rows ?? [];
        this.total = payload.total ?? this.all.length;
        this.numeric = this.types.map((type) => NUMERIC.test(type));
        this.summary = h("span.table-summary");
        this.search = h("input.table-filter", {
            type: "search",
            placeholder: "Filter rows",
            "aria-label": "Filter rows",
            oninput: () => {
                this.#filter = this.search.value.trim().toLowerCase();
                this.#page = 0;
                this.paint();
            },
        });
        this.grid = h("div.table-scroll");
        this.pager = h("div.table-pager");
        this.root = h(
            "div.output-table",
            { onclick: (event) => event.stopPropagation() },
            h("div.table-bar", {}, this.summary, this.search),
            this.grid,
            this.pager,
        );
        this.paint();
    }

    get rows() {
        const kept = this.#filter
            ? this.all.filter((row) =>
                  row.some((cell) =>
                      String(cell ?? "")
                          .toLowerCase()
                          .includes(this.#filter),
                  ),
              )
            : [...this.all];
        if (this.#sort === null || this.#descending === null) return kept;
        const sign = this.#descending ? -1 : 1;
        return kept.sort((a, b) => sign * compare(a[this.#sort], b[this.#sort]));
    }

    order(column) {
        const at = ORDERS.findIndex(([descending]) => descending === (this.#sort === column ? this.#descending : null));
        this.#descending = ORDERS[(at + 1) % ORDERS.length][0];
        this.#sort = column;
        this.paint();
    }

    paint() {
        const rows = this.rows;
        const pages = Math.max(1, Math.ceil(rows.length / PAGE));
        this.#page = Math.min(this.#page, pages - 1);
        const shown = rows.slice(this.#page * PAGE, (this.#page + 1) * PAGE);
        const partial = this.total > this.all.length ? ` · first ${count(this.all.length)} loaded` : "";
        this.summary.textContent = `${count(this.total)} rows × ${this.columns.length} columns${partial}`;
        this.grid.replaceChildren(
            h(
                "table",
                {},
                h(
                    "thead",
                    {},
                    h(
                        "tr",
                        {},
                        this.columns.map((name, at) =>
                            h(
                                "th",
                                {
                                    scope: "col",
                                    className: this.numeric[at] ? "num" : "",
                                    "aria-sort":
                                        this.#sort === at
                                            ? ORDERS.find(([descending]) => descending === this.#descending)[1]
                                            : "none",
                                },
                                h(
                                    "button",
                                    { type: "button", title: this.types[at], onclick: () => this.order(at) },
                                    name,
                                ),
                            ),
                        ),
                    ),
                ),
                h(
                    "tbody",
                    {},
                    shown.map((row) =>
                        h(
                            "tr",
                            {},
                            row.map((cell, at) =>
                                h(
                                    "td",
                                    {
                                        className: [this.numeric[at] && "num", cell === null && "empty"]
                                            .filter(Boolean)
                                            .join(" "),
                                    },
                                    cell === null ? "—" : String(cell),
                                ),
                            ),
                        ),
                    ),
                ),
            ),
        );
        const first = rows.length ? this.#page * PAGE + 1 : 0;
        this.pager.replaceChildren(
            h("span", {}, `${count(first)}–${count(this.#page * PAGE + shown.length)} of ${count(rows.length)}`),
            h("button.tool", { type: "button", disabled: this.#page === 0, onclick: () => this.turn(-1) }, "Previous"),
            h(
                "button.tool",
                { type: "button", disabled: this.#page >= pages - 1, onclick: () => this.turn(1) },
                "Next",
            ),
        );
    }

    turn(by) {
        this.#page += by;
        this.paint();
    }
}

const previews = new WeakMap();

export function preview(payload) {
    previews.has(payload) || previews.set(payload, new TablePreview(payload));
    return previews.get(payload).root;
}
