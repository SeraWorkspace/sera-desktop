import { h, icon } from "../core/dom.js";
import { commands } from "../commands/registry.js";

export class Palette {
    #index = 0;
    #matches = [];

    constructor(root) {
        this.root = root;
        this.input = h("input.palette-input", {
            placeholder: "Search commands, e.g. export png",
            "aria-label": "Command",
            oninput: () => this.filter(),
            onkeydown: (e) => this.key(e),
        });
        this.list = h("ul.palette-list", { role: "listbox" });
        this.dialog = h(
            "div.palette",
            { role: "dialog", "aria-modal": "true" },
            h("div.palette-field", {}, icon("search"), this.input),
            this.list,
            h(
                "div.palette-foot",
                {},
                h("span", {}, h("kbd", {}, "↑"), h("kbd", {}, "↓"), "Move"),
                h("span", {}, h("kbd", {}, "Enter"), "Run"),
                h("span", {}, h("kbd", {}, "Esc"), "Close"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        this.root.hidden = false;
        this.input.value = "";
        this.filter();
        this.input.focus();
    }

    close() {
        this.root.hidden = true;
    }

    filter() {
        this.#matches = commands.search(this.input.value);
        this.#index = 0;
        this.paint();
    }

    paint() {
        this.list.replaceChildren(
            ...this.#matches.map((command, i) =>
                h(
                    "li",
                    {
                        role: "option",
                        "aria-selected": String(i === this.#index),
                        className: i === this.#index ? "on" : "",
                        onmousemove: () => this.#index !== i && ((this.#index = i), this.paint()),
                        onclick: () => this.run(command),
                    },
                    h("span.palette-group", {}, command.group),
                    h("span.palette-title", {}, command.title),
                    command.shortcut && h("kbd", {}, commands.keys(command.id)),
                ),
            ),
        );
        this.#matches.length ||
            this.list.append(h("li.palette-empty", {}, `No command matches “${this.input.value.trim()}”`));
        this.list.children[this.#index]?.scrollIntoView({ block: "nearest" });
    }

    run(command) {
        this.close();
        commands.run(command.id);
    }

    key(event) {
        const moves = { ArrowDown: 1, ArrowUp: -1 };
        if (event.key in moves) {
            event.preventDefault();
            this.#index = (this.#index + moves[event.key] + this.#matches.length) % Math.max(1, this.#matches.length);
            this.paint();
        } else if (event.key === "Enter" && this.#matches[this.#index]) {
            this.run(this.#matches[this.#index]);
        } else if (event.key === "Escape") {
            this.close();
        }
    }
}
