import { h, icon } from "../core/dom.js";
import { count, fixed } from "../core/format.js";
import { store } from "../core/store.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { families } from "../engine/families.js";
import { toasts } from "./toast.js";

const DELAY = 260;
const HEIGHT = 300;
const ROWS = 8;
const GRAINS = ["day", "week", "month", "quarter", "year"];
const NONE = "None";
const PLACES = 6;
const LONG = /^-?\d+\.\d{7,}$/;

const FRAME_STYLE = [
    "<style>",
    "html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}",
    "</style>",
].join("");

const QUIET = [{ name: "no_title", args: {} }];

function figure(value) {
    if (Math.abs(value) >= 1000) return count(Math.round(value));

    if (Number.isInteger(value)) return String(value);

    return fixed(value, 2);
}

const tidy = (text) => (LONG.test(text) ? String(Number(Number(text).toFixed(PLACES))) : text);

const words = (id) => id.replaceAll("_", " ");

class Field {
    constructor(spec) {
        this.spec = spec;
    }

    label(control) {
        return h("label.analysis-field", {}, h("span", {}, this.spec.title), control);
    }
}

class NumberField extends Field {
    render(value, change) {
        const input = h("input", {
            type: "number",
            value,
            "aria-label": this.spec.title,
            oninput: (event) => change(event.target.value),
        });

        return this.label(input);
    }
}

class GrainField extends Field {
    render(value, change) {
        const option = (grain) => h("option", { value: grain, selected: grain === value }, grain);

        const select = h(
            "select",
            { "aria-label": this.spec.title, onchange: (event) => change(event.target.value) },
            GRAINS.map(option),
        );

        return this.label(select);
    }
}

class StepsField extends Field {
    render(value, change) {
        const input = h("input.analysis-steps", {
            type: "text",
            value,
            placeholder: "visit, signup, paid — empty orders steps by reach",
            "aria-label": this.spec.title,
            oninput: (event) => change(event.target.value),
        });

        return this.label(input);
    }
}

const FIELDS = { number: NumberField, grain: GrainField, steps: StepsField };

class RoleField extends Field {
    render(value, change, columns) {
        const named = this.spec.optional ? [NONE, ...columns] : columns;

        const option = (name) => {
            const key = name === NONE ? "" : name;

            return h("option", { value: key, selected: key === value }, name);
        };

        const select = h(
            "select",
            { "aria-label": this.spec.title, onchange: (event) => change(event.target.value) },
            named.map(option),
        );

        const title = this.spec.optional ? `${this.spec.title} (optional)` : this.spec.title;

        return h("label.analysis-field", {}, h("span", {}, title), select);
    }
}

class Chart {
    #asked = 0;

    constructor() {
        this.frame = h("iframe.analysis-frame", { title: "Analysis chart", sandbox: "allow-scripts" });
        this.note = h("p.analysis-undrawn", { role: "alert", hidden: true });
        this.element = h("div.analysis-chart", {}, this.frame, this.note);
    }

    explain(error) {
        const cause = String(error?.message ?? error);

        this.note.textContent = `The chart could not be drawn: ${cause}. The dataset and the code are still right.`;
        this.frame.hidden = true;
        this.note.hidden = false;
    }

    styled(page) {
        const calls = [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET];

        return calls.reduce((html, call) => engine.apply(html, call.name, call.args), page);
    }

    kwargs(picture) {
        const selector = families.get(picture.family)?.selector ?? "variant";
        const width = Math.max(320, Math.round(this.element.clientWidth || 560));

        return { ...picture.kwargs, [selector]: picture.variant, width, height: HEIGHT };
    }

    async draw(picture) {
        const asked = ++this.#asked;

        delete this.frame.dataset.drawn;

        try {
            const page = await engine.render(picture.family, this.kwargs(picture));

            if (asked !== this.#asked) return;

            this.frame.srcdoc = FRAME_STYLE + this.styled(page);
            this.frame.dataset.drawn = picture.family;
            this.frame.hidden = false;
            this.note.hidden = true;
        } catch (error) {
            if (asked === this.#asked) this.explain(error);
        }
    }
}

class Sample {
    element = h("div.analysis-sample");

    show({ names, rows, count: total }) {
        const head = h(
            "thead",
            {},
            h(
                "tr",
                {},
                names.map((name) => h("th", {}, name)),
            ),
        );
        const row = (cells) =>
            h(
                "tr",
                {},
                cells.map((cell) => h("td", {}, tidy(cell))),
            );
        const body = h("tbody", {}, rows.slice(0, ROWS).map(row));
        const more = total > ROWS ? h("p.analysis-more", {}, `${count(total)} rows in all`) : null;

        this.element.replaceChildren(h("table.analysis-table", {}, head, body), more);
    }
}

class Code {
    #code = "";

    constructor() {
        this.text = h("pre.analysis-code", { translate: "no" });
        this.copy = h("button.tool", { type: "button", onclick: () => this.copied() }, "Copy pandas code");

        this.element = h(
            "details.analysis-source",
            {},
            h("summary", {}, "pandas code that gives the same table"),
            this.text,
            h("div.analysis-copy", {}, this.copy),
        );
    }

    show(code) {
        this.#code = code;
        this.text.textContent = code;
    }

    async copied() {
        try {
            await navigator.clipboard.writeText(this.#code);

            this.copy.textContent = "Copied";
        } catch (error) {
            toasts.show(`The code could not be copied, select it instead: ${error.message}`, "error");
        }
    }
}

export class AnalysisDialog {
    #timer = 0;
    #asked = 0;

    constructor(root) {
        this.root = root;
        this.title = h("h2.dialog-title", {}, "Analysis templates");

        this.list = h("div.analysis-templates", {
            role: "tablist",
            "aria-label": "Analysis templates",
            "aria-orientation": "vertical",
        });

        this.heading = h("h3.analysis-heading");
        this.note = h("p.analysis-note");
        this.roles = h("div.analysis-roles");
        this.settings = h("div.analysis-settings");
        this.status = h("p.analysis-status", { role: "status" });
        this.numbers = h("div.analysis-numbers");
        this.chart = new Chart();
        this.shown = h("p.analysis-shown", { hidden: true });
        this.sample = new Sample();
        this.code = new Code();
        this.save = h("button.tool.primary", { type: "submit" }, "Create dataset");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");

        const result = h(
            "div.analysis-result",
            {},
            this.status,
            this.numbers,
            this.chart.element,
            this.shown,
            this.sample.element,
            this.code.element,
        );

        const main = h(
            "section.analysis-main",
            { role: "tabpanel" },
            this.heading,
            this.note,
            h("div.analysis-form", {}, this.roles, this.settings),
            result,
        );

        this.dialog = h(
            "form.dialog.analysis-dialog",
            { role: "dialog", "aria-modal": "true", "aria-label": "Analysis templates" },
            this.title,
            h("div.analysis-body", {}, this.list, main),
            h("div.dialog-actions", {}, h("span.spacer"), this.cancel, this.save),
        );

        this.root.append(this.dialog);
    }

    pick(template) {
        this.template = template;
        this.chosen = this.context.guess(template);

        this.options = Object.fromEntries(template.settings.map((s) => [s.id, s.default]));

        this.draw();
        this.refresh();
    }

    change(part, key, value) {
        this[part] = { ...this[part], [key]: value };

        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.refresh(), DELAY);
    }

    tab(template) {
        const on = template === this.template;

        return h(
            "button.analysis-template",
            {
                type: "button",
                role: "tab",
                className: `analysis-template${on ? " on" : ""}`,
                "aria-selected": String(on),
                dataset: { template: template.id },
                onclick: () => this.pick(template),
            },
            h("strong", {}, template.title),
        );
    }

    draw() {
        const { template, context } = this;

        const role = (spec) => {
            const change = (value) => this.change("chosen", spec.id, value);

            return new RoleField(spec).render(this.chosen[spec.id], change, context.columns(spec));
        };

        const setting = (spec) => {
            const change = (value) => this.change("options", spec.id, value);

            return new FIELDS[spec.field](spec).render(this.options[spec.id], change);
        };

        this.list.replaceChildren(...context.templates.map((t) => this.tab(t)));
        this.heading.textContent = template.title;
        this.note.textContent = template.description;
        this.roles.replaceChildren(...template.roles.map(role));
        this.settings.replaceChildren(...template.settings.map(setting));
    }

    request() {
        return { template: this.template.id, roles: this.chosen, options: this.options };
    }

    async refresh() {
        const asked = ++this.#asked;
        const failed = (error) => ({ fault: String(error?.message ?? error) });

        this.status.className = "analysis-status busy";
        this.status.textContent = "Working it out…";

        const result = await this.context.preview(this.request()).catch(failed);

        if (asked !== this.#asked) return;

        this.show(result);
    }

    show(result) {
        this.result = result;

        if (result.fault) {
            this.status.className = "analysis-status bad";
            this.status.replaceChildren(icon("alert"), result.fault);
            this.root.querySelector(".analysis-result").classList.add("empty");
            this.save.disabled = true;

            return;
        }

        const tile = (n) =>
            h("div.analysis-number", {}, h("span", {}, words(n.name)), h("strong", {}, figure(n.value)));

        this.root.querySelector(".analysis-result").classList.remove("empty");
        this.status.className = "analysis-status";
        this.status.textContent = result.summary;
        this.shown.textContent = result.note;
        this.shown.hidden = !result.note;
        this.numbers.replaceChildren(...result.numbers.map(tile));
        this.sample.show(result);
        this.code.show(result.code);
        this.save.disabled = false;

        this.chart.draw(result.picture);
    }

    open(context, start) {
        this.context = context;
        this.root.hidden = false;

        const first = context.templates.find((t) => t.id === start);

        this.pick(first ?? context.templates[0]);
    }

    ask(context, start) {
        this.open(context, start);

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

                if (this.save.disabled) return;

                finish(this.request());
            };

            this.cancel.onclick = () => finish(null);

            this.dialog.onkeydown = (event) => {
                if (event.key === "Escape") finish(null);
            };
        });
    }
}
