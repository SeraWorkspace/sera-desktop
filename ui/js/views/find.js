import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { finder } from "../commands/find.js";
import { View } from "./view.js";

export class FindBar extends View {
    constructor(root) {
        super(root, ["find"]);
        this.input = h("input", {
            type: "text",
            placeholder: "Find in table",
            "aria-label": "Find in table",
            oninput: (e) => finder.type(e.target.value),
            onkeydown: (e) => this.key(e),
        });
        this.counter = h("span.findbar-count", { "aria-live": "polite" });
        this.root.append(
            icon("search"),
            this.input,
            this.counter,
            h("button.icon-button", { title: "Previous (Shift+Enter)", onclick: () => finder.step(-1) }, "↑"),
            h("button.icon-button", { title: "Next (Enter)", onclick: () => finder.step(1) }, "↓"),
            h("button.icon-button", { title: "Close (Esc)", onclick: () => finder.close() }, icon("x")),
        );
    }

    key(event) {
        if (event.key === "Enter") finder.step(event.shiftKey ? -1 : 1);
        else if (event.key === "Escape") finder.close();
        else return;
        event.preventDefault();
    }

    label() {
        const { query, count: total, rows, at } = store.find;
        if (!query.trim()) return "";
        if (!total) return "No match";
        const shown = total > rows.length ? `${count(rows.length)}+ of ${count(total)}` : count(total);
        return `${at + 1} of ${shown}`;
    }

    render() {
        this.root.hidden = !store.find.open;
        if (this.input.value !== store.find.query) this.input.value = store.find.query;
        this.counter.textContent = this.label();
    }
}
