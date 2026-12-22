import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { scripts } from "../commands/scripts.js";
import { grammars } from "../engine/syntax.js";
import { draggable, droppable } from "../layout/sortable.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const TOPICS = [
    "active",
    "datasets",
    "pipeline",
    "scriptFaults",
    "scriptLogs",
    "scriptHits",
    "scriptOutputs",
    "scriptFolder",
    "library",
    "live",
];

const named = (path) =>
    String(path ?? "")
        .split(/[\\/]/)
        .pop() || String(path ?? "");

const firstLine = (code) =>
    String(code ?? "")
        .split("\n")
        .map((line) => line.trim())
        .find((line) => line && !line.startsWith("//")) ?? "Empty script";

export const where = (fault) => (fault.line ? `Line ${fault.line}${fault.column ? `:${fault.column}` : ""} · ` : "");

export class ScriptPanel extends View {
    constructor(root) {
        super(root, TOPICS);
    }

    counter() {
        const dataset = store.dataset;
        const after = dataset.sourceRows === dataset.fileRows ? "" : ` · ${count(dataset.sourceRows)} after scripts`;
        return h("p.process-counter", {}, `${count(dataset.fileRows ?? dataset.sourceRows)} rows in the file${after}`);
    }

    item(step, index, editable) {
        const fault = scripts.fault(index);
        const grip = h("span.grip", { title: "Drag to reorder" }, icon("grip"));
        const node = h(
            "li.process.script",
            {
                className: `process script${step.enabled ? "" : " off"}${fault ? " broken" : ""}`,
                dataset: { index },
            },
            h(
                "div.process-head",
                {},
                editable && grip,
                h("input", {
                    type: "checkbox",
                    checked: step.enabled,
                    disabled: !editable,
                    title: step.enabled ? "Turn off" : "Turn on",
                    "aria-label": `${step.enabled ? "Turn off" : "Turn on"} ${step.name}`,
                    onchange: () => scripts.toggle(index),
                }),
                h("span.script-order", {}, String(index + 1)),
                h(
                    "button.process-title",
                    { title: editable ? "Edit this script" : "View this script", onclick: () => scripts.edit(index) },
                    h("strong", {}, step.name || `Script ${index + 1}`),
                    h("span.script-line", {}, grammars.get("rhai").paint(firstLine(step.code))),
                ),
                scripts.cached(index) &&
                    h(
                        "span.script-cached",
                        { title: "Reused: neither this script nor what it reads changed since its last run" },
                        "cached",
                    ),
                editable &&
                    h(
                        "button.icon-button",
                        { title: "Remove", "aria-label": `Remove ${step.name}`, onclick: () => scripts.remove(index) },
                        icon("x"),
                    ),
            ),
            fault && h("p.process-fault", { title: fault.message }, icon("alert"), `${where(fault)}${fault.message}`),
        );
        editable && draggable(node, "script", String(index), grip);
        return node;
    }

    adder() {
        const library = store.library;
        return h(
            "div.script-add",
            {},
            h("button.link", { type: "button", onclick: () => scripts.create() }, icon("plus"), "New script…"),
            h(
                "button.link",
                {
                    type: "button",
                    title: "Open a .rhai script as a new step, or a .py script in the Python runner",
                    onclick: () => scripts.import().catch((error) => toasts.error(error)),
                },
                icon("folder"),
                "Open file…",
            ),
            library.length > 0 &&
                h(
                    "select",
                    {
                        "aria-label": "Add a script from your library",
                        onchange: (e) => scripts.insert(e.target.value),
                    },
                    h("option", { value: "", selected: true, disabled: true }, "From library…"),
                    library.map((k) => h("option", { value: k.id }, k.name)),
                ),
        );
    }

    outputs() {
        const list = store.scriptOutputs;
        if (!list.length) return null;
        return h(
            "ul.script-outputs",
            { "aria-label": "Last outputs" },
            list.map((o) =>
                h(
                    "li",
                    { className: o.error ? "bad" : "", title: o.error ?? o.path },
                    icon(o.error ? "alert" : "download"),
                    o.error ? `${o.name}: ${o.error}` : `${o.name} · ${count(o.rows)} rows`,
                ),
            ),
        );
    }

    logs() {
        const lines = store.scriptLogs;
        if (!lines.length) return null;
        return h(
            "details.script-log",
            {},
            h("summary", {}, `Log · ${lines.length} line${lines.length === 1 ? "" : "s"}`),
            h(
                "pre",
                {},
                lines.map((l) => `${store.pipeline.steps[l.index]?.name ?? l.index + 1}: ${l.text}`).join("\n"),
            ),
        );
    }

    footer(editable) {
        const pipeline = store.pipeline;
        return h(
            "div.script-footer",
            {},
            h(
                "label.script-auto",
                { title: "Run the scripts again and save their outputs when the file changes on disk" },
                h("input", {
                    type: "checkbox",
                    checked: !pipeline.manual,
                    disabled: !editable,
                    onchange: (e) => scripts.change({ manual: !e.target.checked }),
                }),
                "Re-run when the file changes",
            ),
            h(
                "p.script-folder",
                { title: store.scriptFolder },
                icon("folder"),
                h("span", {}, `Outputs go to ${named(store.scriptFolder)}`),
                editable &&
                    store.live.mode !== "guest" &&
                    h("button.link", { type: "button", onclick: () => scripts.folder() }, "Change…"),
            ),
            h(
                "div.process-footer",
                {},
                h(
                    "button.tool.primary.script-run",
                    { type: "button", disabled: !editable || !pipeline.steps.length, onclick: () => scripts.run() },
                    icon("play"),
                    "Run",
                ),
                pipeline.steps.length > 0 &&
                    h(
                        "button.link",
                        {
                            type: "button",
                            disabled: !editable,
                            title: "Forget the cached results and run every script again",
                            onclick: () => scripts.fresh(),
                        },
                        "Run fresh",
                    ),
                h("div.spacer"),
                pipeline.steps.length > 0 &&
                    editable &&
                    h("button.link", { type: "button", onclick: () => scripts.list([]) }, "Clear all"),
            ),
        );
    }

    shelf(editable) {
        const library = store.library;
        return h(
            "details.script-library",
            {},
            h("summary", {}, `Your library · ${library.length}`),
            library.length
                ? h(
                      "ul",
                      {},
                      library.map((k) =>
                          h(
                              "li",
                              {},
                              h(
                                  "button.script-kept",
                                  { title: "Edit in your library", onclick: () => scripts.revise(k.id) },
                                  k.name,
                              ),
                              editable &&
                                  h(
                                      "button.icon-button",
                                      {
                                          title: "Add to this pipeline",
                                          "aria-label": `Add ${k.name} to this pipeline`,
                                          onclick: () => scripts.insert(k.id),
                                      },
                                      icon("plus"),
                                  ),
                              h(
                                  "button.icon-button",
                                  {
                                      title: "Remove from your library",
                                      "aria-label": `Remove ${k.name} from your library`,
                                      onclick: () => scripts.forget(k.id),
                                  },
                                  icon("x"),
                              ),
                          ),
                      ),
                  )
                : h("p.empty", {}, "Save a script to your library to reuse it on other files."),
        );
    }

    render() {
        const typing = this.root.contains(document.activeElement) && document.activeElement.matches("select");
        if (typing) return;
        if (store.active === null || !store.dataset) {
            this.fill(h("p.empty", {}, "Open a dataset to clean it with your own scripts."), this.shelf(false));
            return;
        }
        const editable = scripts.editable;
        const steps = store.pipeline.steps ?? [];
        const list = h(
            "ol.processes",
            {},
            steps.map((step, i) => this.item(step, i, editable)),
        );
        editable && droppable(list, "script", ".process", "y", (id, at) => scripts.move(Number(id), at));
        this.fill(
            this.counter(),
            steps.length
                ? list
                : h("p.empty", {}, "No scripts yet. A script gets the table, changes it and can save the result."),
            editable ? this.adder() : h("p.empty", {}, "Read-only: only editors can change or run scripts."),
            this.outputs(),
            this.logs(),
            this.footer(editable),
            this.shelf(editable),
        );
    }
}
