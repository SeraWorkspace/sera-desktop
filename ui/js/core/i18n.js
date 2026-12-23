import { Bus } from "./bus.js";
import { Registry } from "./registry.js";

const VERBATIM = "script, style, textarea, pre, code, [translate='no'], [contenteditable='true']";
const ATTRIBUTES = ["title", "aria-label", "placeholder", "alt", "data-hint"];
const LETTERS = /\p{L}/u;
const LONGEST = 400;
const TAIL = /^(.+?)(\s*\([^()]*\)|…|:)$/s;
const SLOT = /\{(\w+)\}/g;
const SLOTTED = /\{\w+\}/;
const AMOUNTS = new Set(["n", "at", "shown", "total", "received", "used", "budget", "percent", "line", "count"]);
const AMOUNT = /^[^\p{L}]*\d[^\p{L}]*(\p{L}{1,3})?$/u;
const CONNECTOR = 4;

const escape = (text) => text.replace(/[.*+?^$|()[\]\\]/g, "\\$&");

function pattern(source, target) {
    const names = [];
    const parts = source.split(SLOT).map((part, index) => {
        if (index % 2) {
            names.push(part);
            return "(.+?)";
        }
        return escape(part);
    });
    return {
        regex: new RegExp(`^${parts.join("")}$`, "s"),
        names,
        target,
        weight: source.replace(SLOT, "").length,
    };
}

export class Locale {
    constructor(id, name, file = null) {
        this.id = id;
        this.name = name;
        this.file = file;
        this.words = new Map();
        this.patterns = [];
        this.ready = file ? null : Promise.resolve(this);
    }

    get source() {
        return !this.file;
    }

    load() {
        this.ready ??= fetch(this.file)
            .then((response) => response.json())
            .then((entries) => {
                Object.entries(entries).forEach(([source, target]) => this.learn(source, target));
                return this;
            });
        return this.ready;
    }

    learn(source, target) {
        if (!source || !target) return;
        if (SLOTTED.test(source)) {
            this.patterns.push(pattern(source, target));
            this.patterns.sort((a, b) => b.weight - a.weight);
        } else {
            this.words.set(source.trim(), target.trim());
        }
    }

    find(text) {
        const word = this.words.get(text);
        if (word !== undefined) return word;
        for (const { regex, names, target, weight } of this.patterns) {
            const found = regex.exec(text);
            if (!found) continue;
            const values = Object.fromEntries(names.map((name, i) => [name, found[i + 1]]));
            const label = "label" in values ? this.find(values.label) : undefined;
            const loose =
                names.some((name) => AMOUNTS.has(name) && !AMOUNT.test(values[name])) ||
                (weight <= CONNECTOR && "label" in values && (label ?? values.label) === values.label);
            if (loose) continue;
            return target.replace(SLOT, (_, name) => (name === "label" ? (label ?? values[name]) : values[name]));
        }
        const tail = TAIL.exec(text);
        if (tail) {
            const head = this.find(tail[1]);
            if (head !== undefined) return head + tail[2];
        }
        return undefined;
    }

    text(source) {
        if (this.source || typeof source !== "string") return source;
        const trimmed = source.trim();
        if (!trimmed || trimmed.length > LONGEST || !LETTERS.test(trimmed)) return source;
        const found = this.find(trimmed);
        return found === undefined ? source : source.replace(trimmed, found);
    }
}

class Locales extends Registry {
    learn(texts) {
        this.all()
            .filter((locale) => !locale.source)
            .forEach((locale) => locale.learn(texts[this.origin.id], texts[locale.id]));
    }

    get origin() {
        return this.all().find((locale) => locale.source);
    }
}

export const locales = new Locales();
locales.register(new Locale("en", "English"));
locales.register(new Locale("fr", "Français", "locales/fr.json"));

const sealed = (element) => !element || Boolean(element.closest(VERBATIM));
const chosen = (element) => element?.localName === "option" && element.value === element.textContent;

class Translator extends Bus {
    #locale = locales.get("en");
    #texts = new WeakMap();
    #attributes = new WeakMap();
    #observer = new MutationObserver((records) => records.forEach((record) => this.#mutated(record)));

    get locale() {
        return this.#locale;
    }

    text(source) {
        return this.#locale.text(source);
    }

    pick(wanted) {
        const tags = wanted && wanted !== "auto" ? [wanted] : (navigator.languages ?? [navigator.language]);
        return (
            tags.map((tag) => locales.get(String(tag).toLowerCase().split("-")[0])).find(Boolean) ?? locales.get("en")
        );
    }

    async use(wanted, root = document) {
        const locale = await this.pick(wanted)
            .load()
            .catch(() => locales.get("en"));
        this.#locale = locale;
        root.documentElement && (root.documentElement.lang = locale.id);
        this.#observer.disconnect();
        this.#walk(root.body ?? root);
        locale.source ||
            this.#observer.observe(root.body ?? root, {
                subtree: true,
                childList: true,
                characterData: true,
                attributes: true,
                attributeFilter: ATTRIBUTES,
            });
        this.emit("change", locale);
        return locale;
    }

    #mutated(record) {
        if (record.type === "childList") record.addedNodes.forEach((node) => this.#walk(node));
        else if (record.type === "characterData") this.#textNode(record.target);
        else this.#attribute(record.target, record.attributeName);
    }

    #walk(root) {
        if (root.nodeType === Node.TEXT_NODE) return this.#textNode(root);
        if (root.nodeType !== Node.ELEMENT_NODE || sealed(root.parentElement)) return;
        this.#element(root);
        if (root.matches(VERBATIM)) return;
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT, {
            acceptNode: (node) => {
                if (node.nodeType !== Node.ELEMENT_NODE || !node.matches(VERBATIM)) return NodeFilter.FILTER_ACCEPT;
                this.#element(node);
                return NodeFilter.FILTER_REJECT;
            },
        });
        for (let node = walker.nextNode(); node; node = walker.nextNode()) {
            node.nodeType === Node.TEXT_NODE ? this.#textNode(node, true) : this.#element(node);
        }
    }

    #element(element) {
        ATTRIBUTES.forEach((name) => element.hasAttribute(name) && this.#attribute(element, name, true));
    }

    #textNode(node, checked = false) {
        if ((!checked && sealed(node.parentElement)) || chosen(node.parentElement)) return;
        const kept = this.#texts.get(node);
        const source = kept && node.data === kept.shown ? kept.source : node.data;
        const shown = this.text(source);
        this.#texts.set(node, { source, shown });
        node.data === shown || (node.data = shown);
    }

    #attribute(element, name, checked = false) {
        if (!checked && sealed(element.parentElement)) return;
        const value = element.getAttribute(name);
        if (value === null) return;
        const kept = this.#attributes.get(element) ?? {};
        const source = kept[name] && value === kept[name].shown ? kept[name].source : value;
        const shown = this.text(source);
        kept[name] = { source, shown };
        this.#attributes.set(element, kept);
        value === shown || element.setAttribute(name, shown);
    }
}

export const translator = new Translator();
