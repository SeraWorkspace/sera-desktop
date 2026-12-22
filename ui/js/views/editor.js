import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { scripts } from "../commands/scripts.js";
import { grammars, painted } from "../engine/syntax.js";
import { where } from "./scripts.js";
import { toasts } from "./toast.js";

const INDENT = "    ";
const PADDING = 8;

export class ScriptEditor {
    #line = null;

    constructor(root) {
        this.root = root;
        this.name = h("input.script-name", {
            type: "text",
            required: true,
            spellcheck: "false",
            "aria-label": "Script name",
        });
        this.numbers = h("pre.script-gutter", { "aria-hidden": "true" });
        this.mark = h("div.script-mark", { hidden: true });
        this.code = h("textarea.script-code", {
            spellcheck: "false",
            wrap: "off",
            "aria-label": "Script code",
            oninput: () => this.number(),
            onscroll: () => this.scroll(),
            onkeydown: (event) => this.key(event),
        });
        this.paint = painted(this.code, "rhai");
        this.fault = h("p.script-fault", { role: "alert" });
        this.columns = h("div.chips.script-columns");
        this.verbs = h("ul.script-verbs");
        this.keep = h("button.tool", { type: "button" }, "Save to library");
        this.load = h(
            "button.tool",
            { type: "button", title: "Replace the code with a .rhai file", onclick: () => this.open() },
            icon("folder"),
            "Open file…",
        );
        this.export = h(
            "button.tool",
            { type: "button", title: "Save the code as a .rhai file", onclick: () => this.store() },
            icon("download"),
            "Save as…",
        );
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.save = h("button.tool.primary", { type: "submit" }, "Save and run");
        this.dialog = h(
            "form.dialog.script-editor",
            { role: "dialog", "aria-modal": "true", "aria-label": "Script editor" },
            h(
                "div.script-top",
                {},
                h("span.script-badge", {}, "rhai"),
                h("h2.dialog-title", {}, "Script"),
                this.name,
                this.load,
                this.export,
            ),
            h(
                "div.script-body",
                {},
                h(
                    "div.script-area",
                    {},
                    this.numbers,
                    h("div.script-field.code-field.nowrap", {}, this.mark, this.paint, this.code),
                ),
                h("aside.script-help", {}, h("h3", {}, "Columns"), this.columns, h("h3", {}, "Verbs"), this.verbs),
            ),
            this.fault,
            h(
                "p.dialog-text.script-hint",
                {},
                "The data is in table: change it in place or end with a table. Scripts cannot open files or the network; save asks the app to write the result. Ctrl+Enter saves and runs.",
            ),
            h("div.dialog-actions", {}, this.keep, h("div.spacer"), this.cancel, this.save),
        );
        this.root.append(this.dialog);
    }

    get height() {
        return parseFloat(getComputedStyle(this.code).lineHeight) || 18;
    }

    number() {
        const lines = this.code.value.split("\n").length;
        this.numbers.replaceChildren(
            ...Array.from({ length: lines }, (_, i) =>
                h("span", { className: i + 1 === this.#line ? "bad" : "" }, `${i + 1}\n`),
            ),
        );
        this.scroll();
    }

    scroll() {
        this.numbers.scrollTop = this.code.scrollTop;
        this.mark.style.top = `${PADDING + (this.#line - 1) * this.height - this.code.scrollTop}px`;
    }

    insert(text) {
        if (this.code.readOnly) return;
        this.code.focus();
        this.code.setRangeText(text, this.code.selectionStart, this.code.selectionEnd, "end");
        this.code.repaint();
        this.number();
    }

    async open() {
        try {
            const file = await scripts.pick("rhai");
            if (!file) return;
            this.code.value = file.code;
            this.name.value = file.name;
            this.code.repaint();
            this.show(null);
        } catch (error) {
            toasts.error(error);
        }
        this.code.focus();
    }

    async store() {
        try {
            await scripts.write(this.name.value.trim(), this.code.value, "rhai");
        } catch (error) {
            toasts.error(error);
        }
    }

    key(event) {
        if (event.key === "Tab" && !event.shiftKey && !this.code.readOnly) {
            event.preventDefault();
            this.insert(INDENT);
        }
    }

    help() {
        this.columns.replaceChildren(
            ...store.sourceColumns.map((name) =>
                h(
                    "button.chip",
                    { type: "button", title: "Insert this name", onclick: () => this.insert(`"${name}"`) },
                    name,
                ),
            ),
        );
        this.verbs.replaceChildren(
            ...store.scriptCatalog.verbs.map((verb) =>
                h(
                    "li",
                    {},
                    h(
                        "button",
                        { type: "button", title: "Insert", onclick: () => this.insert(verb.signature) },
                        h("code", {}, grammars.get("rhai").paint(verb.signature)),
                        h("span", {}, verb.description),
                    ),
                ),
            ),
        );
    }

    show(fault) {
        this.#line = fault?.line ?? null;
        this.mark.hidden = !this.#line;
        this.fault.hidden = !fault;
        this.fault.textContent = fault ? `${where(fault)}${fault.message}` : "";
        this.number();
    }

    edit(script, fault, { readonly = false, library = false } = {}) {
        this.name.value = script.name ?? "";
        this.code.value = script.code ?? "";
        this.name.readOnly = this.code.readOnly = readonly;
        this.keep.hidden = readonly || library;
        this.load.hidden = readonly;
        this.code.repaint();
        this.save.hidden = readonly;
        this.save.textContent = library ? "Save" : "Save and run";
        this.cancel.textContent = readonly ? "Close" : "Cancel";
        this.help();
        this.root.hidden = false;
        this.show(fault);
        this.code.focus();
        this.code.setSelectionRange(0, 0);
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.keep.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            const done = (keep) => {
                if (!this.dialog.reportValidity()) return;
                close({ name: this.name.value.trim(), code: this.code.value, library: keep });
            };
            this.dialog.onsubmit = (event) => {
                event.preventDefault();
                readonly ? close(null) : done(false);
            };
            this.keep.onclick = () => done(true);
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => {
                if (event.key === "Escape") {
                    event.preventDefault();
                    close(null);
                }
                if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
                    event.preventDefault();
                    readonly ? close(null) : done(false);
                }
            };
        });
    }
}
