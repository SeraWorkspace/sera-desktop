import { h } from "../core/dom.js";

export class SheetsDialog {
    constructor(root) {
        this.root = root;
        this.list = h("ul.sheets-list");
        this.title = h("h2.dialog-title", {}, "Choose sheets");
        this.open = h("button.tool.primary", { type: "submit" }, "Open");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.sheets",
            { role: "dialog", "aria-modal": "true", "aria-label": "Choose sheets" },
            this.title,
            this.list,
            h("div.dialog-actions", {}, this.cancel, this.open),
        );
        this.root.append(this.dialog);
    }

    row(name, index) {
        const box = h("input", { type: "checkbox", value: name });
        box.checked = index === 0;
        box.onchange = () => this.settle();
        return h("li", {}, h("label.sheet", {}, box, h("span", {}, name)));
    }

    picked() {
        return [...this.list.querySelectorAll("input:checked")].map((box) => box.value);
    }

    settle() {
        const count = this.picked().length;
        this.open.disabled = count === 0;
        this.open.textContent = count > 1 ? `Open ${count} sheets` : "Open";
    }

    ask(path, sections) {
        this.title.textContent = `Choose sheets in ${String(path).split(/[\\/]/).pop()}`;
        this.list.replaceChildren(...sections.map((name, index) => this.row(name, index)));
        this.settle();
        this.root.hidden = false;
        this.list.querySelector("input")?.focus();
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
