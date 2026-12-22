import { call, dialog } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "./toast.js";

const KINDS = new Map([
    ["venv", "Virtual environment"],
    ["conda", "Conda"],
    ["kernel", "Jupyter kernel"],
    ["system", "System"],
]);

const words = (text) => text.split(/[\s,]+/).filter(Boolean);

export class KernelDialog {
    #found = [];

    constructor(root) {
        this.root = root;
        this.intro = h("p.dialog-text");
        this.list = h("ul.kernel-list", { role: "listbox", "aria-label": "Python installs" });
        this.other = h("input.kernel-other", {
            type: "text",
            placeholder: "Path to a python executable",
            "aria-label": "Other Python",
            onkeydown: (e) => e.key === "Enter" && this.use(this.other.value),
        });
        this.packages = h("input.kernel-packages", {
            type: "text",
            placeholder: "pandas scikit-learn==1.5",
            "aria-label": "Packages to install",
            onkeydown: (e) => e.key === "Enter" && this.install(),
        });
        this.installing = h("button.tool", { type: "button", onclick: () => this.install() }, "Install");
        this.output = h("pre.kernel-output", { hidden: true, tabindex: "0", "aria-label": "Install output" });
        this.dialog = h(
            "div.dialog.kernel",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Notebook kernel",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Notebook kernel"),
            this.intro,
            this.list,
            h(
                "div.kernel-row",
                {},
                this.other,
                h("button.tool", { type: "button", onclick: () => this.browse() }, "Browse…"),
                h("button.tool", { type: "button", onclick: () => this.use(this.other.value) }, "Use"),
            ),
            h("h3.kernel-heading", {}, "Install packages"),
            h("div.kernel-row", {}, this.packages, this.installing),
            this.output,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.restart() }, "Restart kernel"),
                h("button.tool.primary", { type: "button", onclick: () => this.close() }, "Close"),
            ),
        );
        this.root.append(this.dialog);
    }

    get chosen() {
        return store.notebook?.kernel?.interpreter ?? "";
    }

    async open(focus = "list") {
        if (!store.notebook) return toasts.show("Open a notebook first");
        this.#found = [];
        this.output.hidden = true;
        this.paint("Looking for Python installs…");
        this.root.hidden = false;
        (focus === "install" ? this.packages : this.dialog.querySelector("button")).focus();
        const { found, kernel } = await call("notebooks.interpreters", { path: store.notebook.path });
        notebooks.kernel(kernel);
        this.#found = found;
        this.paint();
    }

    close() {
        this.root.hidden = true;
    }

    paint(waiting = null) {
        const name = store.notebook?.name ?? "";
        this.intro.textContent = `${name} runs with ${this.chosen}. Choosing another Python restarts the kernel and clears its variables.`;
        const known = this.#found.some((found) => found.path === this.chosen);
        this.other.value = known ? "" : this.chosen;
        this.list.replaceChildren(
            ...(waiting
                ? [h("li.kernel-empty", {}, waiting)]
                : this.#found.length
                  ? this.#found.map((found) => this.item(found))
                  : [h("li.kernel-empty", {}, "No Python install was found. Type the path of one below.")]),
        );
    }

    item(found) {
        const selected = found.path === this.chosen;
        return h(
            "li.kernel-item",
            {
                role: "option",
                tabindex: "0",
                "aria-selected": String(selected),
                title: found.path,
                onclick: () => this.use(found.path),
                onkeydown: (e) => (e.key === "Enter" || e.key === " ") && this.use(found.path),
            },
            h("strong", {}, found.label),
            h("span.kernel-kind", {}, KINDS.get(found.kind) ?? found.kind),
            h("span.kernel-version", {}, found.version),
            h("code.kernel-path", {}, found.path),
        );
    }

    async browse() {
        const picked = await dialog().open({ multiple: false, directory: false });
        if (picked) await this.use([picked].flat()[0]);
    }

    async use(interpreter) {
        const path = String(interpreter ?? "").trim();
        if (!path || path === this.chosen) return;
        await notebooks.choose(path).catch((error) => toasts.error(error));
        this.paint();
    }

    async install() {
        const packages = words(this.packages.value);
        if (!packages.length) return this.packages.focus();
        this.installing.disabled = true;
        this.output.hidden = false;
        this.output.textContent = `Installing ${packages.join(", ")} into ${this.chosen}…`;
        try {
            const installed = await notebooks.install(packages);
            this.output.textContent = installed.output;
            installed.ok && (this.packages.value = "");
        } catch (error) {
            this.output.textContent = String(error);
        } finally {
            this.installing.disabled = false;
        }
    }

    async restart() {
        await notebooks.restart().catch((error) => toasts.error(error));
    }
}
