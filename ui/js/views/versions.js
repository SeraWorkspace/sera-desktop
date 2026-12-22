import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { versions } from "../commands/versions.js";
import { View } from "./view.js";

const when = (ms) => new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });

export class VersionsPanel extends View {
    #picked = new Set();

    constructor(root) {
        super(root, ["active", "versions", "live"]);
        this.name = h("input.version-name", {
            placeholder: "Name this version",
            "aria-label": "Version name",
            onkeydown: (e) => e.key === "Enter" && this.save(),
        });
    }

    async save() {
        await versions.save(this.name.value);
        this.name.value = "";
    }

    pick(id, on) {
        on ? this.#picked.add(id) : this.#picked.delete(id);
        this.#picked.size > 2 && this.#picked.delete([...this.#picked][0]);
        this.render();
    }

    compare() {
        const [before, after] = store.versions
            .filter((version) => this.#picked.has(version.id))
            .sort((a, b) => a.number - b.number)
            .map((version) => ({ dataset: store.active, version: version.id }));
        versions.compare(before, after);
    }

    item(version) {
        const picked = this.#picked.has(version.id);
        return h(
            "li.version",
            { className: `version${picked ? " picked" : ""}` },
            h("input", {
                type: "checkbox",
                checked: picked,
                "aria-label": `Pick ${version.label} to compare`,
                onchange: (e) => this.pick(version.id, e.target.checked),
            }),
            h(
                "div.version-text",
                {},
                h("strong", {}, version.label),
                h(
                    "span",
                    {},
                    `${when(version.saved)} · ${count(version.rows)} × ${version.columns} · ${bytes(version.bytes)}`,
                ),
            ),
            h(
                "div.version-actions",
                {},
                h(
                    "button.link",
                    {
                        type: "button",
                        title: "Compare this version with the data as it is now",
                        onclick: () => versions.compare({ dataset: store.active, version: version.id }),
                    },
                    "Diff",
                ),
                h(
                    "button.link",
                    {
                        type: "button",
                        title: "Open this version as its own dataset",
                        onclick: () => versions.restore(version),
                    },
                    "Restore",
                ),
                h(
                    "button.icon-button",
                    {
                        title: "Remove",
                        "aria-label": `Remove ${version.label}`,
                        onclick: () => versions.remove(version),
                    },
                    icon("x"),
                ),
            ),
        );
    }

    render() {
        if (store.active === null) {
            this.fill(h("p.empty", {}, "Open a dataset to keep versions of it."));
            return;
        }
        const list = store.versions;
        this.#picked.forEach((id) => list.some((v) => v.id === id) || this.#picked.delete(id));
        this.fill(
            store.live.mode !== "guest" &&
                h(
                    "div.version-save",
                    {},
                    this.name,
                    h("button.tool", { type: "button", onclick: () => this.save() }, icon("plus"), "Save version"),
                ),
            list.length
                ? h(
                      "ul.versions",
                      {},
                      list.map((version) => this.item(version)),
                  )
                : h(
                      "p.empty",
                      {},
                      "No version yet. A version keeps the data as you see it, after scripts and processes.",
                  ),
            list.length > 1 &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        disabled: this.#picked.size !== 2,
                        title: "Tick two versions to compare them",
                        onclick: () => this.compare(),
                    },
                    "Compare the two picked",
                ),
        );
    }
}
