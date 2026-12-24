import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { processes } from "../commands/processes.js";
import { commands } from "../commands/registry.js";
import { formulas } from "../commands/formulas.js";
import { cleaning } from "../commands/cleaning.js";
import { draggable, droppable } from "../layout/sortable.js";
import { View } from "./view.js";

export class ProcessPanel extends View {
    #open = null;

    constructor(root) {
        super(root, [
            "active",
            "processes",
            "faults",
            "effects",
            "sourceColumns",
            "processCatalog",
            "datasets",
            "history",
            "cleaners",
        ]);
    }

    fault(index) {
        return store.faults.find((f) => f.index === index)?.message;
    }

    counter() {
        const dataset = store.dataset;
        const rows =
            dataset.rows === dataset.sourceRows
                ? `${count(dataset.rows)} rows`
                : `${count(dataset.rows)} of ${count(dataset.sourceRows)} rows`;
        const total = store.sourceColumns.length;
        const columns =
            dataset.columns === total
                ? `${total} columns`
                : dataset.columns > total
                  ? `${dataset.columns} columns, ${dataset.columns - total} calculated`
                  : `${dataset.columns} of ${total} columns`;
        return h("p.process-counter", {}, `${rows} · ${columns}`);
    }

    item(process, index) {
        const action = processes.action(process.action);
        const form = processes.form(process);
        const fault = this.fault(index);
        const open = this.#open === index;
        const grip = h("span.grip", { title: "Drag to reorder" }, icon("grip"));
        const node = h(
            "li.process",
            {
                className: `process${process.enabled ? "" : " off"}${fault ? " broken" : ""}${open ? " open" : ""}`,
                dataset: { index },
            },
            h(
                "div.process-head",
                {},
                grip,
                h("input", {
                    type: "checkbox",
                    checked: process.enabled,
                    title: process.enabled ? "Turn off" : "Turn on",
                    "aria-label": `${process.enabled ? "Turn off" : "Turn on"} ${action?.title ?? process.action}`,
                    onchange: () => processes.toggle(index),
                }),
                h(
                    "button.process-title",
                    { "aria-expanded": String(open), onclick: () => this.edit(open ? null : index) },
                    h("strong", {}, action?.title ?? process.action),
                    h("span", {}, form?.summary(process) ?? ""),
                ),
                h(
                    "button.icon-button",
                    {
                        title: "Remove",
                        "aria-label": `Remove ${action?.title ?? "process"}`,
                        onclick: () => this.drop(index),
                    },
                    icon("x"),
                ),
            ),
            fault && h("p.process-fault", {}, icon("alert"), fault),
            this.effect(index),
            open &&
                form &&
                h(
                    "div.process-editor",
                    {},
                    form.editor(process, (patch) => processes.update(index, patch)),
                ),
        );
        draggable(node, "process", String(index), grip);
        return node;
    }

    effect(index) {
        const effect = store.effects.find((e) => e.index === index);
        if (!effect || this.fault(index)) return null;
        const [before, after] = effect.rows;
        const text =
            before !== after
                ? `${count(before)} → ${count(after)} rows`
                : effect.cells === 1
                  ? "1 cell changed"
                  : `${count(effect.cells)} cells changed`;
        return h("p.process-effect", {}, text);
    }

    edit(index) {
        this.#open = index;
        this.render();
    }

    drop(index) {
        this.#open = this.#open === index ? null : this.#open > index ? this.#open - 1 : this.#open;
        processes.remove(index);
    }

    adder() {
        return h(
            "label.process-add",
            {},
            icon("plus"),
            h(
                "select",
                {
                    "aria-label": "Add a process",
                    onchange: (e) => {
                        const form = processes.action(e.target.value)?.form;
                        if (form === "formula" || form === "clean") {
                            e.target.value = "";
                            return form === "formula" ? formulas.add() : cleaning.open();
                        }
                        this.#open = store.processes.length;
                        processes.add(e.target.value);
                    },
                },
                h("option", { value: "", selected: true, disabled: true }, "Add a process…"),
                store.processCatalog.actions.map((a) => h("option", { value: a.id }, a.title)),
            ),
        );
    }

    footer() {
        const others = store.datasets.filter((d) => d.id !== store.active);
        const { undo, redo } = store.history;
        if (!others.length && !undo && !redo && !store.processes.length) return null;
        return h(
            "div.process-footer",
            {},
            others.length > 0 &&
                h(
                    "select",
                    {
                        "aria-label": "Copy processes from another file",
                        onchange: (e) => processes.copy(Number(e.target.value)),
                    },
                    h("option", { value: "", selected: true, disabled: true }, "Copy from…"),
                    others.map((d) => h("option", { value: d.id }, d.name)),
                ),
            h("div.spacer"),
            h(
                "button.icon-button",
                {
                    title: commands.hint("edit.undo") || "Undo",
                    "aria-label": "Undo",
                    disabled: !undo,
                    onclick: () => processes.undo(),
                },
                "↶",
            ),
            h(
                "button.icon-button",
                {
                    title: commands.hint("edit.redo") || "Redo",
                    "aria-label": "Redo",
                    disabled: !redo,
                    onclick: () => processes.redo(),
                },
                "↷",
            ),
            store.processes.length > 0 && h("button.link", { onclick: () => processes.clear() }, "Clear all"),
        );
    }

    render() {
        const typing =
            this.root.contains(document.activeElement) && document.activeElement.matches("input:not([type=checkbox])");
        if (typing) return;
        if (store.active === null || !store.dataset) {
            this.fill(h("p.empty", {}, "Open a dataset to filter its rows and columns."));
            return;
        }
        const list = h(
            "ol.processes",
            {},
            store.processes.map((p, i) => this.item(p, i)),
        );
        droppable(list, "process", ".process", "y", (id, at) => processes.move(Number(id), at));
        this.fill(
            this.counter(),
            store.processes.length
                ? list
                : h(
                      "p.empty",
                      {},
                      "Everything is shown. Add a process to filter rows or hide columns, or use the grid.",
                  ),
            this.adder(),
            this.footer(),
        );
    }
}
