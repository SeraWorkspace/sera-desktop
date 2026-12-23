import { Registry } from "../core/registry.js";
import { translator } from "../core/i18n.js";
import { toasts } from "../views/toast.js";

const MAC = /Mac|iPhone|iPad/.test(navigator.platform);
const ECHO = 400;
const MODIFIERS = new Set(["Control", "Shift", "Alt", "Meta"]);
const NAMES = { " ": "Space", Esc: "Escape", Up: "ArrowUp", Down: "ArrowDown", Left: "ArrowLeft", Right: "ArrowRight" };

const named = (key) => NAMES[key] ?? (key.length === 1 ? key.toUpperCase() : key);

export function combo(event) {
    if (MODIFIERS.has(event.key)) return null;
    return [
        (MAC ? event.metaKey : event.ctrlKey) && "Mod",
        event.shiftKey && "Shift",
        event.altKey && "Alt",
        named(event.code?.startsWith("Digit") ? event.code.slice(5) : event.key),
    ]
        .filter(Boolean)
        .join("+");
}

export class Command {
    constructor(id, run, enabled = () => true, { fields = true } = {}) {
        this.id = id;
        this.run = run;
        this.enabled = enabled;
        this.fields = fields;
        this.title = id;
        this.shortcut = null;
        this.preset = null;
        this.rank = Infinity;
    }

    describe({ title, shortcut, default: preset }, rank) {
        this.title = title;
        this.shortcut = shortcut;
        this.preset = preset ?? null;
        this.rank = rank;
    }

    get group() {
        return this.id.split(".")[0];
    }

    matches(event) {
        return Boolean(this.shortcut) && combo(event) === this.shortcut;
    }
}

class Commands extends Registry {
    #pressed = { id: null, at: 0 };
    #synced = "";
    held = false;

    describe(catalog) {
        catalog.forEach((entry, rank) => this.get(entry.id)?.describe(entry, rank));
    }

    available() {
        return this.all().filter((c) => c.enabled());
    }

    search(query, pool = this.available()) {
        const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
        return pool.filter((c) => {
            const haystack = `${c.group} ${c.title} ${translator.text(c.title)} ${c.id}`.toLowerCase();
            return words.every((word) => haystack.includes(word));
        });
    }

    keys(id) {
        return this.shown(this.get(id)?.shortcut);
    }

    shown(shortcut) {
        return this.caps(shortcut).join(MAC ? "" : "+");
    }

    caps(shortcut) {
        return shortcut ? shortcut.replace("Mod", MAC ? "⌘" : "Ctrl").split(/\+(?=.)/) : [];
    }

    hint(id) {
        const command = this.get(id);
        const keys = this.keys(id);
        return command ? `${command.title}${keys ? ` (${keys})` : ""}` : "";
    }

    async run(id) {
        const command = this.get(id);
        if (!command?.enabled()) return;
        try {
            await command.run();
        } catch (error) {
            toasts.error(error);
        }
    }

    listen(target) {
        target.addEventListener("keydown", (event) => {
            const typing = event.target.closest?.("input, textarea, select, [contenteditable]");
            const command = this.available().find((c) => c.matches(event) && (c.fields || !typing));
            if (command) {
                event.preventDefault();
                this.#pressed = { id: command.id, at: performance.now() };
                this.run(command.id);
            }
        });
    }

    picked(id) {
        const echo = this.#pressed.id === id && performance.now() - this.#pressed.at < ECHO;
        echo || this.held || this.run(id);
    }

    async sync(send) {
        const states = Object.fromEntries(this.all().map((c) => [c.id, Boolean(c.enabled())]));
        const key = JSON.stringify(states);
        if (key === this.#synced) return;
        this.#synced = key;
        await send(states);
    }
}

export const commands = new Commands();
