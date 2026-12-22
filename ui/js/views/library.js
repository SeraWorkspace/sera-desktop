import { h } from "../core/dom.js";
import { catalog } from "../engine/catalog.js";
import { toasts } from "./toast.js";

const ORIGINS = new Map([
    ["device", "Installed on this computer"],
    ["release", "Downloaded from the latest release"],
    ["engine", "Bundled with Sera Desktop"],
]);

const tail = (path) => String(path).split(/[\\/]/).slice(-3).join("/");

export class LibraryDialog {
    constructor(root) {
        this.root = root;
        this.active = h("div.library-active");
        this.list = h("ul.library-list");
        this.note = h("p.library-note");
        this.install = h(
            "button.tool",
            { type: "button", onclick: () => this.run(() => this.installed()) },
            "Install SeraPlot",
        );
        this.again = h(
            "button.tool",
            { type: "button", onclick: () => this.run(() => this.reload(true)) },
            "Check again",
        );
        this.dialog = h(
            "div.dialog.library",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "SeraPlot library",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "SeraPlot library"),
            h(
                "p.dialog-text",
                {},
                "The chart types, their variants and the chart methods come from the SeraPlot installed with your Python. Pick the install to read them from.",
            ),
            this.active,
            this.list,
            this.note,
            h(
                "div.dialog-actions",
                {},
                this.install,
                this.again,
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Done"),
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    async open() {
        this.root.hidden = false;
        this.dialog.querySelector("button.primary").focus();
        await this.run(() => this.reload(false));
    }

    close() {
        this.root.hidden = true;
    }

    async run(task) {
        this.dialog.classList.add("busy");
        this.dialog.querySelectorAll("button").forEach((button) => (button.disabled = true));
        try {
            await task();
        } catch (error) {
            toasts.error(error);
        } finally {
            this.dialog.classList.remove("busy");
            this.dialog.querySelectorAll("button:not(.used)").forEach((button) => (button.disabled = false));
            this.root.hidden ||
                this.dialog.contains(document.activeElement) ||
                this.dialog.querySelector("button.primary").focus();
        }
    }

    async reload(wait) {
        wait && (await catalog.load(true));
        this.show(await catalog.status());
    }

    async installed() {
        this.note.textContent = "Installing SeraPlot with pip…";
        const result = await catalog.install();
        result.ok || toasts.error(new Error(result.output.trim().split("\n").pop() || "pip failed"));
        this.show(await catalog.status());
    }

    async use(install) {
        await catalog.choose(install.interpreter);
        this.show(await catalog.status());
        toasts.show(`Charts now come from ${catalog.title}`);
    }

    row(install, source) {
        const used = source.origin === "device" && source.package === install.package;
        return h(
            "li.library-install",
            { className: `library-install${used ? " on" : ""}` },
            h(
                "div.library-head",
                {},
                h("strong", {}, install.label),
                h("span.library-version", {}, `SeraPlot ${install.version}`),
            ),
            h("code.library-path", { title: install.interpreter }, tail(install.interpreter)),
            h(
                "button.tool",
                {
                    type: "button",
                    className: `tool${used ? " used" : ""}`,
                    disabled: used,
                    onclick: () => this.run(() => this.use(install)),
                },
                used ? "In use" : "Use",
            ),
        );
    }

    show({ source, title, interpreter, status }) {
        this.active.replaceChildren(h("strong", {}, title), h("span", {}, ORIGINS.get(source.origin) ?? source.origin));
        this.list.replaceChildren(
            ...status.installs.map((install) => this.row(install, source)),
            ...(status.installs.length
                ? []
                : [h("li.library-empty", {}, "No Python environment on this computer has SeraPlot yet.")]),
        );
        this.note.textContent = status.error ?? status.missing ?? "";
        this.install.hidden = source.origin === "device";
        this.install.title = `pip install seraplot into ${interpreter}`;
    }
}
