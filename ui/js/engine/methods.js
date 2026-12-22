import { Registry } from "../core/registry.js";
import { engine } from "./engine.js";
import { locales } from "../core/i18n.js";

const HIDDEN = new Set(["save", "export_png", "export_svg", "to_svg", "dev", "csp_safe", "frames"]);

export const words = (key) => key.replace(/_/g, " ").replace(/^\w/, (c) => c.toUpperCase());

export class Param {
    constructor({ name, ty, en, fr }) {
        locales.learn({ en, fr });
        this.name = name;
        this.type = ty;
        this.doc = en;
        this.optional = /\|\s*None$/.test(ty);
    }

    get input() {
        return "text";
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

export class NumberParam extends Param {
    get input() {
        return "number";
    }

    parse(text) {
        return Number(text);
    }
}

export class IntegerParam extends NumberParam {
    parse(text) {
        return Math.round(Number(text));
    }
}

export class FlagParam extends Param {
    get input() {
        return "checkbox";
    }

    parse(checked) {
        return Boolean(checked);
    }

    empty(checked) {
        return !checked;
    }
}

export class ListParam extends Param {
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
        return (value ?? []).join(", ");
    }

    empty(text) {
        return this.parse(text).length === 0;
    }
}

export class NumbersParam extends ListParam {
    item(text) {
        return Number(text);
    }
}

export class IntegersParam extends ListParam {
    item(text) {
        return Math.round(Number(text));
    }
}

const PARAMS = new Map([
    ["str", TextParam],
    ["float", NumberParam],
    ["int", IntegerParam],
    ["bool", FlagParam],
    ["list[str]", ListParam],
    ["list[float]", NumbersParam],
    ["list[int]", IntegersParam],
]);

const base = (type) => type.replace(/\s*\|\s*None$/, "");

export class Method {
    constructor({ name, en, fr, params }) {
        locales.learn({ en, fr });
        this.id = name;
        this.title = words(name);
        this.doc = en;
        this.params = params.map((param) => new (PARAMS.get(base(param.ty)))(param));
    }

    static supports({ name, params }) {
        return !HIDDEN.has(name) && !name.includes(".") && params.every((param) => PARAMS.has(base(param.ty)));
    }

    apply(html, args) {
        try {
            return engine.apply(html, this.id, args);
        } catch (error) {
            throw new Error(`${this.title}: ${error?.message ?? error}`);
        }
    }
}

export const methods = new Registry();

export async function discover() {
    const docs = await engine.table("docs");
    docs.filter((doc) => doc.category === "chart_method" && Method.supports(doc))
        .filter((doc) => !methods.has(doc.name))
        .forEach((doc) => methods.register(new Method(doc)));
}

export function decorate(html, calls = []) {
    return calls
        .filter((call) => call.enabled !== false && methods.has(call.name))
        .reduce((page, call) => methods.get(call.name).apply(page, call.args ?? {}), html);
}
