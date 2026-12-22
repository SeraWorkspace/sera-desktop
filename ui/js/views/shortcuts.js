import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { combo, commands } from "../commands/registry.js";
import { toasts } from "./toast.js";

export class ShortcutsDialog {
    #recording = null;

    constructor(root) {
        this.root = root;
        this.filter = h("input.shortcuts-filter", {
            placeholder: "Filter commands",
            "aria-label": "Filter commands",
            oninput: () => this.paint(),
        });
        this.list = h("ul.shortcuts-list");
        this.summary = h("span.shortcuts-summary");
        this.dialog = h(
            "div.dialog.shortcuts",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Keyboard shortcuts",
                onkeydown: (e) => e.key === "Escape" && !this.#recording && this.close(),
            },
            h("h2.dialog-title", {}, "Keyboard shortcuts"),
            this.filter,
            this.list,
            h(
                "div.dialog-actions",
                {},
                this.summary,
                h("button.tool", { type: "button", onclick: () => this.reset() }, "Reset all"),
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Done"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        this.root.hidden = false;
        this.filter.value = "";
        this.paint();
        this.filter.focus();
    }

    close() {
        this.stop();
        this.root.hidden = true;
    }

    paint() {
        const shown = commands.search(this.filter.value, commands.all()).sort((a, b) => a.rank - b.rank);
        const groups = Map.groupBy(shown, (command) => command.group);
        this.list.replaceChildren(
            ...[...groups].flatMap(([group, members]) => [
                h("li.shortcuts-group", { role: "presentation" }, group),
                ...members.map((command) => this.row(command)),
            ]),
        );
        shown.length ||
            this.list.append(h("li.shortcuts-empty", {}, `No command matches “${this.filter.value.trim()}”`));
        const changed = commands.all().filter((command) => command.shortcut !== command.preset).length;
        this.summary.textContent = changed ? `${changed} changed` : "";
    }

    row(command) {
        const recording = this.#recording === command.id;
        const key = h(
            "button.shortcut-key",
            {
                type: "button",
                className: `shortcut-key${recording ? " recording" : ""}${command.shortcut ? "" : " unbound"}`,
                title: "Click, then press the new keys. Backspace removes the shortcut, Escape cancels.",
                onclick: () => this.record(command.id),
                onkeydown: (e) => recording && this.capture(e, command),
                onblur: () => recording && this.stop(),
            },
            recording
                ? "Press keys…"
                : command.shortcut
                  ? commands.caps(command.shortcut).map((cap) => h("kbd", {}, cap))
                  : "Add",
        );
        const changed = command.shortcut !== command.preset;
        return h(
            "li",
            {},
            h("span.shortcut-title", {}, command.title),
            key,
            h(
                "button.icon-button.shortcut-reset",
                {
                    type: "button",
                    hidden: !changed,
                    title: `Back to ${commands.shown(command.preset) || "no shortcut"}`,
                    "aria-label": "Reset shortcut",
                    onclick: () => this.reset(command.id),
                },
                icon("reset"),
            ),
        );
    }

    record(id) {
        this.#recording = id;
        commands.held = true;
        this.paint();
        this.list.querySelector(".shortcut-key.recording")?.focus();
    }

    stop() {
        if (!this.#recording) return;
        this.#recording = null;
        commands.held = false;
        this.paint();
    }

    capture(event, command) {
        event.preventDefault();
        event.stopPropagation();
        if (event.key === "Escape") return this.stop();
        const shortcut = event.key === "Backspace" || event.key === "Delete" ? null : combo(event);
        if (shortcut === null && event.key !== "Backspace" && event.key !== "Delete") return;
        this.apply(call("shortcuts.set", { id: command.id, shortcut }));
    }

    reset(id) {
        this.apply(call("shortcuts.reset", id ? { id } : {}));
    }

    async apply(request) {
        try {
            commands.describe(await request);
            store.set({ keymap: store.keymap + 1 });
            this.#recording = null;
            commands.held = false;
            this.paint();
        } catch (error) {
            toasts.error(error);
        }
    }
}
