import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { bytes } from "../core/format.js";
import { preferences } from "../layout/preferences.js";

const RECENT = 8;
const POLL = 150;

export class UrlDialog {
    constructor(root) {
        this.root = root;
        this.recent = h("datalist", { id: "url-recent" });
        this.input = h("input.url-input", {
            type: "url",
            required: true,
            list: "url-recent",
            placeholder: "https://example.org/data.csv",
            spellcheck: "false",
            "aria-label": "Address of the file",
        });
        this.bar = h("progress.url-progress", { max: 1 });
        this.status = h("p.dialog-text.url-status", { role: "status" });
        this.open = h("button.tool.primary", { type: "submit" }, "Open");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.url",
            { role: "dialog", "aria-modal": "true", "aria-label": "Open from URL" },
            h("h2.dialog-title", {}, "Open from URL"),
            h("p.dialog-text", {}, "Downloads a CSV, JSON, spreadsheet or SQLite file over HTTPS, then opens it."),
            this.input,
            this.recent,
            this.bar,
            this.status,
            h("div.dialog-actions", {}, this.cancel, this.open),
        );
        this.root.append(this.dialog);
    }

    busy(id) {
        this.id = id;
        this.input.disabled = this.open.disabled = Boolean(id);
        this.bar.hidden = !id;
        this.bar.removeAttribute("value");
    }

    show(state) {
        if (!state || this.id === null) return;
        const { received, total } = state;
        total ? (this.bar.value = received / total) : this.bar.removeAttribute("value");
        this.status.textContent = total ? `${bytes(received)} of ${bytes(total)}` : `${bytes(received)} received`;
    }

    remember(url) {
        const recent = [url, ...preferences.get("urls", []).filter((u) => u !== url)].slice(0, RECENT);
        preferences.set("urls", recent);
    }

    async download(url) {
        const id = crypto.randomUUID();
        this.busy(id);
        this.status.textContent = "Connecting…";
        const timer = setInterval(() => call("downloads.progress", { id }).then((state) => this.show(state)), POLL);
        try {
            const result = await call("downloads.start", { id, url });
            this.remember(url);
            return result;
        } finally {
            clearInterval(timer);
            this.busy(null);
        }
    }

    ask() {
        this.recent.replaceChildren(...preferences.get("urls", []).map((url) => h("option", { value: url })));
        this.input.value = "";
        this.status.textContent = "";
        this.busy(null);
        this.root.hidden = false;
        this.input.focus();
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            const stop = (event) => {
                event.preventDefault();
                this.id ? call("downloads.cancel", { id: this.id }) : close(null);
            };
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                try {
                    close(await this.download(this.input.value.trim()));
                } catch (error) {
                    this.root.hidden || (this.status.textContent = String(error?.message ?? error));
                    this.input.select();
                }
            };
            this.cancel.onclick = stop;
            this.dialog.onkeydown = (event) => event.key === "Escape" && stop(event);
        });
    }
}
