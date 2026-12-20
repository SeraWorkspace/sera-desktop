import { Registry } from "../core/registry.js";
import { toasts } from "../views/toast.js";

const MAC = /Mac|iPhone|iPad/.test(navigator.platform);
const ECHO = 400;

export class Command {
    constructor(id, run, enabled = () => true, { fields = true } = {}) {
        this.id = id;
        this.run = run;
        this.enabled = enabled;
        this.fields = fields;
        this.title = id;
        this.shortcut = null;
    }

    describe({ title, shortcut }) {
        this.title = title;
        this.shortcut = shortcut;
    }

    matches(event) {
        if (!this.shortcut) return false;
        const parts = this.shortcut.split("+");
        const key = parts.pop();
        const mod = parts.includes("Mod");
        return (
            event.key.toLowerCase() === key.toLowerCase() &&
            (MAC ? event.metaKey : event.ctrlKey) === mod &&
            event.shiftKey === parts.includes("Shift") &&
            event.altKey === parts.includes("Alt")
        );
    }
}

class Commands extends Registry {
    #pressed = { id: null, at: 0 };
    #synced = "";

    describe(catalog) {
        catalog.forEach((entry) => this.get(entry.id)?.describe(entry));
    }

    available() {
        return this.all().filter((c) => c.enabled());
    }

    search(query) {
        const needle = query.trim().toLowerCase();
        return this.available().filter(
            (c) => !needle || c.title.toLowerCase().includes(needle) || c.id.includes(needle),
        );
    }

    keys(id) {
        const shortcut = this.get(id)?.shortcut;
        return shortcut ? shortcut.replace("Mod", MAC ? "⌘" : "Ctrl").replaceAll("+", MAC ? "" : "+") : "";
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
        echo || this.run(id);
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
