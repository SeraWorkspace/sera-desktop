import { Registry } from "../core/registry.js";
import { engine } from "./engine.js";
import { invocation } from "./literal.js";
import { param, words } from "./methods.js";

const SCALARS = new Map([
    ["boolean", "bool"],
    ["number", "float"],
    ["string", "str"],
]);

const SUPPLIED = ["title", "width", "height", "variant"];

const DEPTH = /_?3d$/;

export function typeOf(value) {
    if (!Array.isArray(value)) return SCALARS.get(typeof value) ?? "any";
    const inner = [...new Set(value.map(typeOf))];
    return inner.length === 1 && inner[0] !== "any" ? `list[${inner[0]}]` : "any";
}

export class Choice {
    constructor(id, source) {
        this.id = id;
        this.source = source;
        this.options = [];
    }

    async load() {
        this.options = await this.source();
        return this;
    }
}

export const choices = new Registry();

choices.register(
    new Choice("map", async () => (await engine.regions()).regions.map((region) => [region.key, region.display_name])),
);

export class Setting {
    constructor(name, { example, required = false, type = typeOf(example) } = {}) {
        this.name = name;
        this.title = words(name);
        this.example = example;
        this.required = required;
        this.param = param({ name, ty: type, en: "" });
    }

    get data() {
        return this.param.kinds.length > 0;
    }

    get options() {
        return choices.get(this.name)?.options ?? [];
    }
}

export class Variant {
    #demo = null;
    #named = null;
    #settings = null;

    constructor(entry, { key, aliases = [] }) {
        this.entry = entry;
        this.key = key;
        this.aliases = aliases;
    }

    get demo() {
        this.#demo ??= invocation(engine.ask("demo", { family: this.entry.id, variant: this.key })) ?? {
            args: [],
            kwargs: {},
        };
        return this.#demo;
    }

    get value() {
        return this.demo.kwargs[this.entry.selector] ?? this.key;
    }

    get example() {
        return Object.fromEntries(Object.entries(this.demo.kwargs).filter(([name]) => this.entry.accepts(name)));
    }

    get named() {
        this.#named ??= JSON.parse(
            engine.ask("trueRequiredParams", { family: this.entry.id, variant: this.key }) || "[]",
        ).filter((name) => this.entry.accepts(name));
        return this.#named;
    }

    get required() {
        return [...new Set(this.named.filter((name) => name in this.demo.kwargs))];
    }

    get settings() {
        this.#settings ??= this.collect(this.example);
        return this.#settings;
    }

    collect(example) {
        const required = this.required;
        return [...new Set([...required, ...this.named, ...Object.keys(example)])].map(
            (name) =>
                new Setting(name, {
                    example: example[name],
                    required: required.includes(name),
                    type: name in example ? typeOf(example[name]) : catalog.type(name),
                }),
        );
    }

    setting(name) {
        return this.settings.find((setting) => setting.name === name) ?? catalog.setting(name);
    }
}

export class Entry {
    #selector = null;

    constructor(id, { kind = "2d", default: fallback, variants = [], axes = {} }) {
        this.id = id;
        this.kind = kind;
        this.default = fallback;
        this.axes = axes;
        this.variants = variants.map((variant) => new Variant(this, variant));
    }

    get title() {
        const flat = words(this.id.replace(DEPTH, ""));
        return DEPTH.test(this.id) ? `3D ${flat.toLowerCase()}` : flat;
    }

    get selector() {
        this.#selector ??=
            this.variants.reduce(
                (found, variant) =>
                    found ??
                    (variant.key === this.default
                        ? null
                        : Object.keys(variant.demo.kwargs).find((name) => variant.demo.kwargs[name] === variant.key)),
                null,
            ) ?? "variant";
        return this.#selector;
    }

    get spec() {
        return { id: this.id, title: this.title, shaper: "columns", roles: [] };
    }

    get terms() {
        return [this.id, this.title, this.kind, ...this.variants.flatMap((v) => [v.key, ...v.aliases])]
            .join(" ")
            .replace(/_/g, " ")
            .toLowerCase();
    }

    accepts(name) {
        return ![...SUPPLIED, this.selector, ...Object.keys(this.axes)].includes(name);
    }

    variant(key) {
        return (
            this.variants.find((variant) => variant.key === key) ??
            this.variants.find((variant) => variant.key === this.default) ??
            this.variants[0]
        );
    }
}

class Catalog extends Registry {
    #types = null;

    async load() {
        const raw = await engine.catalog();
        Object.entries(raw)
            .filter(([id]) => !this.has(id))
            .forEach(([id, entry]) => this.register(new Entry(id, entry)));
        await Promise.all(choices.all().map((choice) => choice.load()));
        return this;
    }

    get types() {
        this.#types ??= new Map(
            this.all().flatMap((entry) =>
                entry.variants.flatMap((variant) =>
                    Object.entries(variant.example).map(([name, value]) => [name, typeOf(value)]),
                ),
            ),
        );
        return this.#types;
    }

    type(name) {
        return this.types.get(name) ?? "any";
    }

    setting(name) {
        return new Setting(name, { type: this.type(name) });
    }

    vocabulary() {
        return [...this.types.keys()].sort().map((name) => this.setting(name));
    }
}

export const catalog = new Catalog();
