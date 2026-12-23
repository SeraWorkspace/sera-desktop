import { call, desktop, listen } from "../core/ipc.js";
import { Bus } from "../core/bus.js";
import { effects } from "./effects.js";
import { engine } from "./engine.js";
import { Method, methods, param, words } from "./methods.js";

export const SUPPLIED = ["title", "width", "height"];

const EVENT = "catalog";

export class Setting {
    constructor(spec, example, options = [], hints = []) {
        this.spec = spec;
        this.name = spec.name;
        this.title = words(spec.name);
        this.example = example;
        this.required = Boolean(spec.required);
        this.options = options;
        this.hints = hints;
        this.param = param(spec);
    }

    get kinds() {
        return this.spec.kinds ?? [];
    }

    get multiple() {
        return Boolean(this.spec.multiple);
    }

    get data() {
        return this.kinds.length > 0;
    }

    accepts(kind) {
        return this.kinds.includes(kind);
    }
}

export class Variant {
    #settings = null;

    constructor(catalog, { key, aliases = [], signature, example, demo = false }) {
        this.catalog = catalog;
        this.key = key;
        this.aliases = aliases;
        this.demo = demo;
        this.signature = signature;
        this.index = example;
    }

    get names() {
        return [this.key, ...this.aliases];
    }

    get example() {
        return this.catalog.examples[this.index] ?? {};
    }

    get settings() {
        this.#settings ??= (this.catalog.signatures[this.signature] ?? []).map((spec) =>
            this.catalog.setting(spec, this.example[spec.name]),
        );
        return this.#settings;
    }

    get required() {
        return this.settings.filter((setting) => setting.required);
    }

    setting(name) {
        return this.settings.find((setting) => setting.name === name) ?? this.catalog.named(name);
    }
}

export class Beyond {
    constructor({ families = [], variants = [], methods = [] } = {}, selectors = new Map()) {
        this.families = new Set(families);
        this.variants = new Set(variants);
        this.methods = new Set(methods);
        this.selectors = selectors;
    }

    draws(family, kwargs = {}) {
        return this.families.has(family) || this.variants.has(`${family}:${kwargs[this.selectors.get(family)]}`);
    }

    applies(calls = []) {
        return calls.some((call) => this.methods.has(call.name));
    }
}

class Catalog extends Bus {
    version = "";
    title = "";
    source = null;
    count = 0;
    signatures = [];
    examples = [];
    vocabulary = new Map();
    choices = new Map();
    hints = new Map();
    beyond = new Beyond();
    #words = null;
    #listening = null;

    adopt(wire) {
        this.version = wire.version;
        this.title = wire.title;
        this.source = wire.source;
        this.count = wire.variants;
        this.signatures = wire.signatures;
        this.examples = wire.examples;
        this.choices = new Map(Object.entries(wire.choices ?? {}));
        this.hints = new Map(Object.entries(wire.hints ?? {}));
        this.beyond = new Beyond(wire.beyond, new Map(wire.families.map((family) => [family.id, family.selector])));
        engine.delegate((family, kwargs) => (this.beyond.draws(family, kwargs) ? this.draw(family, kwargs, []) : null));
        this.vocabulary = new Map(wire.vocabulary.map((spec) => [spec.name, spec]));
        this.#words = null;
        methods.replace(wire.methods.map((spec) => new Method(spec)));
        effects.reset();
        this.emit("adopt", wire);
        return wire;
    }

    async load(wait = false) {
        return this.adopt(await call("catalog.get", { wait }));
    }

    watch(handler) {
        this.on("adopt", handler);
        this.#listening ??= desktop() && listen(EVENT, () => this.load());
        return this;
    }

    setting(spec, example) {
        return new Setting(spec, example, this.choices.get(spec.name) ?? [], this.hints.get(spec.name) ?? []);
    }

    named(name) {
        return this.setting(this.vocabulary.get(name) ?? { name, form: "any", type: "any", kinds: [] });
    }

    words() {
        this.#words ??= [...this.vocabulary.keys()].map((name) => this.named(name));
        return this.#words;
    }

    status() {
        return call("catalog.status");
    }

    async draw(family, kwargs, calls) {
        const drawn = await call("catalog.draw", { family, kwargs, methods: calls });
        return drawn.html;
    }

    async choose(interpreter) {
        await call("catalog.choose", { interpreter });
        return this.load();
    }

    async install() {
        const installed = await call("catalog.install");
        await this.load();
        return installed;
    }
}

export const catalog = new Catalog();
