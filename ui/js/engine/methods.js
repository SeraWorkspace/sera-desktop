import { Registry } from "../core/registry.js";
import { engine } from "./engine.js";
import { locales } from "../core/i18n.js";

const STILL = "<style data-still>*{animation:none!important;transition:none!important}</style>";
const RELEASE = '<script>document.querySelectorAll("style[data-still]").forEach((still) => still.remove())</script>';
const BODY = "</body>";

const closing = (html, tail) => {
    const at = html.lastIndexOf(BODY);
    return at < 0 ? html + tail : html.slice(0, at) + tail + html.slice(at);
};

export const words = (key) => key.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

export class Param {
    constructor({
        name,
        form = "any",
        type = "any",
        doc = "",
        fr = "",
        optional = false,
        default: fallback = null,
        choices = [],
    }) {
        locales.learn({ en: doc, fr });
        this.name = name;
        this.form = form;
        this.type = type;
        this.doc = doc;
        this.optional = optional;
        this.fallback = fallback;
        this.choices = choices;
    }

    get input() {
        return "text";
    }

    get sample() {
        return "A";
    }

    parse(text) {
        return text;
    }

    show(value) {
        return value ?? "";
    }

    empty(text) {
        return text === "";
    }
}

export class TextParam extends Param {}

export class ColorParam extends Param {
    get input() {
        return "color";
    }

    get sample() {
        return "#e11d48";
    }
}

export class ChoiceParam extends Param {
    get input() {
        return "select";
    }

    get sample() {
        return this.choices[0];
    }
}

export class ValueParam extends Param {
    get sample() {
        return 0;
    }

    parse(text) {
        try {
            return JSON.parse(text);
        } catch {
            return text;
        }
    }

    show(value) {
        return typeof value === "string" ? value : value === undefined ? "" : JSON.stringify(value);
    }

    empty(text) {
        return String(text).trim() === "";
    }
}

export class NumberParam extends Param {
    get input() {
        return "number";
    }

    get sample() {
        return 1;
    }

    parse(text) {
        return Number(text);
    }
}

export class IntegerParam extends NumberParam {
    get sample() {
        return 0;
    }

    parse(text) {
        return Math.round(Number(text));
    }
}

export class FlagParam extends Param {
    get input() {
        return "checkbox";
    }

    get sample() {
        return true;
    }

    parse(checked) {
        return Boolean(checked);
    }

    empty(checked) {
        return !checked;
    }
}

export class ListParam extends Param {
    get input() {
        return "list";
    }

    get sample() {
        return [this.item("A")];
    }

    item(text) {
        return text;
    }

    parse(text) {
        return text
            .split(",")
            .map((part) => part.trim())
            .filter(Boolean)
            .map((part) => this.item(part));
    }

    show(value) {
        return Array.isArray(value) ? value.join(", ") : (value ?? "");
    }

    empty(text) {
        return this.parse(text).length === 0;
    }
}

export class NumbersParam extends ListParam {
    get sample() {
        return [1];
    }

    item(text) {
        return Number(text);
    }
}

export class IntegersParam extends ListParam {
    get sample() {
        return [0];
    }

    item(text) {
        return Math.round(Number(text));
    }
}

export class ColorsParam extends IntegersParam {
    get input() {
        return "colors";
    }

    get sample() {
        return [this.item("#e11d48")];
    }

    item(text) {
        const digits = text.trim().replace(/^(#|0x)/i, "");
        const hex = /^[\da-f]{3}$/i.test(digits) ? [...digits].map((digit) => digit + digit).join("") : digits;
        return /^[\da-f]{6}$/i.test(hex) ? parseInt(hex, 16) : Math.round(Number(text));
    }

    parse(text) {
        return super.parse(text).filter(Number.isFinite);
    }

    show(value) {
        return Array.isArray(value)
            ? value
                  .map((color) => (Number.isFinite(color) ? `#${color.toString(16).padStart(6, "0")}` : color))
                  .join(", ")
            : (value ?? "");
    }
}

const FORMS = new Map([
    ["text", TextParam],
    ["color", ColorParam],
    ["number", NumberParam],
    ["integer", IntegerParam],
    ["flag", FlagParam],
    ["texts", ListParam],
    ["numbers", NumbersParam],
    ["integers", IntegersParam],
    ["colors", ColorsParam],
]);

export function param(spec) {
    if (spec.choices?.length) return new ChoiceParam(spec);
    return new (FORMS.get(spec.form) ?? ValueParam)(spec);
}

export class Method {
    constructor({ id, title, group = "", doc = "", fr = "", aliases = [], params }) {
        locales.learn({ en: doc, fr });
        this.id = id;
        this.title = title;
        this.group = group;
        this.doc = doc;
        this.aliases = aliases;
        this.params = params.map(param);
        this.terms = [id, title, ...aliases, doc].join(" ").replace(/_/g, " ").toLowerCase();
    }

    get summary() {
        return this.doc.split(/(?<=\.)\s/)[0] ?? "";
    }

    get sample() {
        return Object.fromEntries(
            this.params.filter((param) => !param.optional).map((param) => [param.name, param.sample]),
        );
    }

    get defaults() {
        return Object.fromEntries(
            this.params.filter((param) => param.fallback !== null).map((param) => [param.name, param.fallback]),
        );
    }

    matches(words) {
        return words.every((word) => this.terms.includes(word));
    }

    apply(html, args) {
        try {
            return engine.apply(html, this.id, { ...this.defaults, ...args });
        } catch (error) {
            throw new Error(`${this.title}: ${error?.message ?? error}`);
        }
    }
}

export const methods = new Registry();

export function decorate(html, calls = []) {
    const applied = calls.filter((call) => call.enabled !== false && methods.has(call.name));
    if (!applied.length) return html;
    const page = applied.reduce(
        (drawn, call) => methods.get(call.name).apply(drawn, call.args ?? {}),
        closing(html, STILL),
    );
    return closing(page, RELEASE);
}
