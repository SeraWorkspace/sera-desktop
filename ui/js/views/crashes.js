import { call } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { toasts } from "./toast.js";

const plural = (n) => `${n} report${n === 1 ? "" : "s"}`;

export class CrashDialog {
    #reports = [];
    #selected = 0;

    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.list = h("ul.crash-list", { role: "listbox", "aria-label": "Crash reports" });
        this.text = h("pre.crash-text", { tabindex: "0", "aria-label": "Report content" });
        this.ask = h("input", { type: "checkbox", onchange: () => this.remember() });
        this.send = h("button.tool.primary", { type: "button", onclick: () => this.submit() }, "Send report…");
        this.discard = h("button.tool", { type: "button", onclick: () => this.drop([this.current?.id]) }, "Discard");
        this.dialog = h(
            "div.dialog.crashes",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Crash reports",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Crash reports"),
            this.intro,
            h("div.crash-body", {}, this.list, this.text),
            h(
                "div.dialog-actions",
                {},
                h("label.crash-ask", {}, this.ask, "Ask me when Sera Desktop starts"),
                h(
                    "button.tool",
                    { type: "button", onclick: () => this.drop(this.#reports.map((r) => r.id)) },
                    "Discard all",
                ),
                this.discard,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                this.send,
            ),
        );
        this.root.append(this.dialog);
    }

    get current() {
        return this.#reports[this.#selected] ?? null;
    }

    async open() {
        const { ask, reports } = await call("crashes.list");
        this.ask.checked = ask;
        this.#reports = reports;
        this.#selected = 0;
        this.paint();
        this.root.hidden = false;
        (reports.length ? this.send : this.dialog.querySelector("button")).focus();
    }

    close() {
        this.root.hidden = true;
    }

    paint() {
        const count = this.#reports.length;
        this.intro.textContent = count
            ? `Sera Desktop kept ${plural(count)} about problems it hit. Nothing is sent unless you choose to: Send opens a GitHub issue in your browser with exactly the text below, which you can still edit or cancel.`
            : "No crash reports. When Sera Desktop hits a problem it keeps a report here, on this computer only.";
        this.list.replaceChildren(
            ...this.#reports.map((report, at) =>
                h(
                    "li.crash-item",
                    {
                        role: "option",
                        tabindex: "0",
                        "aria-selected": String(at === this.#selected),
                        onclick: () => this.select(at),
                        onkeydown: (e) => (e.key === "Enter" || e.key === " ") && this.select(at),
                    },
                    h("strong", {}, report.message.slice(0, 80)),
                    h("span", {}, `${report.kind} · ${new Date(report.at).toLocaleString()}`),
                ),
            ),
        );
        this.text.textContent = this.current?.text ?? "";
        this.send.disabled = this.discard.disabled = !this.current;
    }

    select(at) {
        this.#selected = at;
        this.paint();
    }

    async submit() {
        if (!this.current) return;
        await call("crashes.send", { id: this.current.id }).catch((error) => toasts.error(error));
        await this.refresh();
    }

    async drop(ids) {
        await call("crashes.discard", { ids: ids.filter(Boolean) });
        await this.refresh();
    }

    async refresh() {
        this.#reports = (await call("crashes.list")).reports;
        this.#selected = Math.min(this.#selected, Math.max(0, this.#reports.length - 1));
        this.paint();
    }

    remember() {
        return call("crashes.ask", { ask: this.ask.checked });
    }
}
