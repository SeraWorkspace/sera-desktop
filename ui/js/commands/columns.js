import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { menu, MenuEntry } from "../views/menu.js";
import { paints } from "./paints.js";
import { formulas } from "./formulas.js";
import { cleaning } from "./cleaning.js";

const measured = (column) => column.kind === "numeric" || column.kind === "date";
const numbers = () => store.schema.filter((c) => c.kind === "numeric");

export class ColumnAction {
    constructor(id, title, run, applies = () => true) {
        this.id = id;
        this.title = title;
        this.run = run;
        this.applies = applies;
    }
}

function chart(column) {
    const histogram = column.kind === "numeric";
    store.set({ mode: "chart", column: column.name });
    store.setChart({
        family: histogram ? "histogram" : "bar",
        bindings: histogram ? { values: column.name } : { labels: column.name, values: numbers()[0]?.name ?? "" },
        aggregate: histogram ? store.chart.aggregate : "count",
        variant: "",
        window: [0, 1],
        params: {},
        example: false,
    });
}

class Columns {
    dialog = null;

    attach(dialog) {
        this.dialog = dialog;
    }

    show(section) {
        return (column) => this.dialog.show(section, column);
    }

    open(event, column) {
        store.set({ column: column.name });
        menu.open(
            event,
            actions
                .all()
                .map((action) => new MenuEntry(action.title, () => action.run(column), action.applies(column))),
        );
    }
}

export const columns = new Columns();
export const actions = new Registry();

actions.register(new ColumnAction("visualize", "Visualize distribution", columns.show("distribution")));
actions.register(new ColumnAction("statistics", "Statistics", columns.show("statistics"), measured));
actions.register(
    new ColumnAction("anomalies", "Find anomalies", columns.show("anomalies"), (column) => column.kind === "numeric"),
);
actions.register(
    new ColumnAction(
        "chart",
        "Chart this column",
        chart,
        (column) => column.kind === "numeric" || numbers().length > 0,
    ),
);
actions.register(new ColumnAction("paint", "Conditional formatting…", (column) => paints.edit(column)));
actions.register(new ColumnAction("clean", "Clean…", (column) => cleaning.open(column.name)));
actions.register(
    new ColumnAction("formula", "Add a formula column…", (column) =>
        formulas.add(/^[A-Za-z_][A-Za-z0-9_]*$/.test(column.name) ? column.name : `[${column.name}]`),
    ),
);
actions.register(new ColumnAction("code", "Python code…", columns.show("code")));
