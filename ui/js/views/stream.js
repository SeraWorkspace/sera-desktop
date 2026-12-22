import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { preferences } from "../layout/preferences.js";

export class StreamDialog {
    #feeds = [];

    constructor(root) {
        this.root = root;
        this.feed = h("select.stream-feed", { "aria-label": "Source", onchange: () => this.pick() });
        this.target = h("input.stream-input", {
            required: true,
            spellcheck: "false",
            "aria-label": "Address, port or path",
        });
        this.name = h("input.stream-input", { placeholder: "sensor", spellcheck: "false", "aria-label": "Name" });
        this.status = h("p.dialog-text.stream-status", { role: "status" });
        this.start = h("button.tool.primary", { type: "submit" }, "Start");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.dialog = h(
            "form.dialog.stream",
            { role: "dialog", "aria-modal": "true", "aria-label": "Open a live stream" },
            h("h2.dialog-title", {}, "Open a live stream"),
            h(
                "p.dialog-text",
                {},
                "Lines of CSV, with a header first, or JSON objects, one per line. Every line is recorded, and the table and its charts follow as they arrive.",
            ),
            h(
                "div.stream-fields",
                {},
                h("label.field", {}, h("span", {}, "Source"), this.feed),
                h("label.field", {}, h("span", {}, "Address, port or path"), this.target),
                h("label.field", {}, h("span", {}, "Name"), this.name),
            ),
            this.status,
            h("div.dialog-actions", {}, this.cancel, this.start),
        );
        this.root.append(this.dialog);
    }

    pick() {
        const feed = this.#feeds.find((f) => f.id === this.feed.value);
        this.target.placeholder = feed?.hint ?? "";
        preferences.set("stream", this.feed.value);
    }

    async ask() {
        this.#feeds = await call("streams.feeds");
        this.feed.replaceChildren(...this.#feeds.map((feed) => h("option", { value: feed.id }, feed.title)));
        this.feed.value = preferences.get("stream", this.#feeds[0]?.id);
        this.pick();
        this.status.textContent = "";
        this.start.disabled = false;
        this.root.hidden = false;
        this.target.focus();
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                this.start.disabled = true;
                this.status.textContent = "Waiting for the first line…";
                try {
                    close(
                        await call("streams.start", {
                            feed: this.feed.value,
                            target: this.target.value,
                            name: this.name.value.trim() || null,
                        }),
                    );
                } catch (error) {
                    this.status.textContent = String(error?.message ?? error);
                    this.start.disabled = false;
                    this.target.select();
                }
            };
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => event.key === "Escape" && close(null);
        });
    }
}
