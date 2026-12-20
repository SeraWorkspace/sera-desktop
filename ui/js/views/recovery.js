import { h } from "../core/dom.js";

const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

export class RecoveryDialog {
    constructor(root) {
        this.root = root;
        this.text = h("p.dialog-text");
        this.restore = h("button.tool.primary", { type: "submit" }, "Restore");
        this.discard = h("button.tool", { type: "button" }, "Discard");
        this.dialog = h(
            "form.dialog",
            { role: "alertdialog", "aria-modal": "true", "aria-label": "Restore the last session" },
            h("h2.dialog-title", {}, "Restore your last session?"),
            this.text,
            h("div.dialog-actions", {}, this.discard, this.restore),
        );
        this.root.append(this.dialog);
    }

    ask(found) {
        const count = found.datasets ?? 0;
        const when = found.saved ? new Date(found.saved).toLocaleString() : "recently";
        const project = found.project ? ` from ${String(found.project).split(/[\\/]/).pop()}` : "";
        this.text.textContent = `Sera Desktop closed unexpectedly. ${plural(count, "dataset")}${project} ${count === 1 ? "was" : "were"} saved ${when}.`;
        this.root.hidden = false;
        this.restore.focus();
        return new Promise((resolve) => {
            const answer = (value) => (event) => {
                event.preventDefault();
                this.root.hidden = true;
                this.dialog.onsubmit = this.discard.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.dialog.onsubmit = answer(true);
            this.discard.onclick = answer(false);
            this.dialog.onkeydown = (event) => event.key === "Escape" && answer(false)(event);
        });
    }
}
