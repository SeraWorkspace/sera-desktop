import { h } from "../core/dom.js";

export class SectionsDialog {
    constructor(root) {
        this.root = root;
        this.list = h("ul.sections-list");
        this.title = h("h2.dialog-title");
        this.query = h("textarea.sections-query", {
            rows: 3,
            spellcheck: "false",
            placeholder: "SELECT region, SUM(amount) FROM sales GROUP BY region",
            "aria-label": "SQL query",
        });
        this.querying = h("label.sections-label", {}, "Or run a query", this.query);
        this.open = h("button.tool.primary", { type: "submit" }, "Open");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.sections",
            { role: "dialog", "aria-modal": "true" },
            this.title,
            this.list,
            this.querying,
            h("div.dialog-actions", {}, this.cancel, this.open),
        );
        this.query.oninput = () => this.settle();
        this.query.onkeydown = (event) =>
            event.key === "Enter" && (event.ctrlKey || event.metaKey) && this.dialog.requestSubmit();
        this.root.append(this.dialog);
    }

    row(name, index) {
        const box = h("input", { type: "checkbox", value: name });
        box.checked = index === 0;
        box.onchange = () => this.settle();
        return h("li", {}, h("label.section", {}, box, h("span", { title: name }, name)));
    }

    picked() {
        const query = this.query.value.trim();
        return [...[...this.list.querySelectorAll("input:checked")].map((box) => box.value), ...(query ? [query] : [])];
    }

    settle() {
        const count = this.picked().length;
        this.open.disabled = count === 0;
        this.open.textContent = count > 1 ? `Open ${count}` : "Open";
    }

    ask(path, { sections, noun, queries }) {
        const file = String(path).split(/[\\/]/).pop();
        this.title.textContent = `Choose ${noun}s in ${file}`;
        this.dialog.setAttribute("aria-label", this.title.textContent);
        this.list.replaceChildren(...sections.map((name, index) => this.row(name, index)));
        this.list.hidden = sections.length === 0;
        this.querying.hidden = !queries;
        this.query.value = "";
        this.query.placeholder = sections.length ? `SELECT * FROM ${sections[0]}` : "SELECT …";
        this.settle();
        this.root.hidden = false;
        (this.list.querySelector("input") ?? this.query).focus();
        return new Promise((resolve) => {
            const answer = (value) => (event) => {
                event.preventDefault();
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value());
            };
            this.dialog.onsubmit = answer(() => this.picked());
            this.cancel.onclick = answer(() => []);
            this.dialog.onkeydown = (event) => event.key === "Escape" && answer(() => [])(event);
        });
    }
}
