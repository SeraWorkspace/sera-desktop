import { h } from "../core/dom.js";
import { plugins } from "../commands/plugins.js";
import { toasts } from "./toast.js";

const STANDINGS = {
    new: ["Not installed", "Install"],
    update: ["Update available", "Update"],
    installed: ["Installed", null],
    newer: ["Newer version installed", null],
    incompatible: ["Needs a newer Sera Desktop", null],
};

const ALL = "";

export const monogram = (name) =>
    h(
        "span.plugin-monogram",
        { "aria-hidden": "true" },
        name
            .split(/\s+/)
            .map((word) => word[0])
            .join("")
            .slice(0, 2)
            .toUpperCase(),
    );

export const badge = (listing) =>
    listing.icon ? h("img.plugin-icon", { src: listing.icon, alt: "" }) : monogram(listing.name);

export class PluginCatalog {
    #listings = [];
    #categories = [];
    #address = "";
    #fallback = "";
    #selected = null;
    #category = ALL;
    #busy = null;
    #problem = null;
    #loaded = false;

    constructor(manager) {
        this.manager = manager;
        this.search = h("input.plugin-source", {
            type: "search",
            spellcheck: false,
            placeholder: "Search plugins by name, author or keyword",
            "aria-label": "Search the catalog",
            oninput: () => this.manager.render(),
        });
        this.categories = h("select.plugin-category", {
            "aria-label": "Category",
            onchange: (e) => ((this.#category = e.target.value), this.manager.render()),
        });
        this.address = h("input.plugin-source.plugin-address", {
            type: "text",
            spellcheck: false,
            "aria-label": "Catalog address",
            onkeydown: (e) => e.key === "Enter" && this.point(this.address.value),
        });
        this.bar = h(
            "div.plugin-install.plugin-browse",
            { role: "search", "aria-label": "Find a plugin" },
            this.search,
            this.categories,
            h("button.tool", { type: "button", onclick: () => this.load(true) }, "Refresh"),
        );
    }

    get shown() {
        const query = this.search.value.trim().toLowerCase();
        return this.#listings.filter(
            (listing) =>
                (this.#category === ALL || listing.category === this.#category) &&
                (!query ||
                    [
                        listing.id,
                        listing.name,
                        listing.description,
                        listing.author,
                        listing.category,
                        ...listing.keywords,
                    ]
                        .join(" ")
                        .toLowerCase()
                        .includes(query)),
        );
    }

    async open() {
        if (!this.#loaded) await this.load(false);
    }

    async load(fresh) {
        this.#busy = "catalog";
        this.manager.render();
        try {
            const browsed = await plugins.catalog(fresh);
            this.#listings = browsed.plugins;
            this.#categories = browsed.categories;
            this.#address = browsed.address;
            this.#fallback = browsed.default;
            this.#problem = null;
        } catch (error) {
            this.#problem = String(error);
        }
        this.#loaded = true;
        this.#busy = null;
        this.manager.render();
    }

    async point(address) {
        try {
            await plugins.point(address.trim() || this.#fallback);
            await this.load(true);
            toasts.show("Reading plugins from the new catalog");
        } catch (error) {
            toasts.error(error);
        }
    }

    async get(listing) {
        this.#busy = listing.id;
        this.manager.render();
        try {
            const installed = await plugins.get(listing.id);
            await this.load(false);
            this.manager.installed(installed, listing.standing === "update" ? "Updated" : "Installed");
        } catch (error) {
            this.#busy = null;
            this.manager.render();
            toasts.error(error);
        }
    }

    select(id) {
        this.#selected = id;
        this.manager.render();
    }

    render(list, detail) {
        const shown = this.shown;
        if (!shown.some((listing) => listing.id === this.#selected)) this.#selected = shown[0]?.id ?? null;
        this.categories.replaceChildren(
            h("option", { value: ALL }, "Every category"),
            ...this.#categories.map((category) => h("option", { value: category }, category)),
        );
        this.categories.value = this.#category;
        this.address.value = this.#address;
        list.setAttribute("aria-label", "Plugins in the catalog");
        list.replaceChildren(
            ...shown.map((listing) => this.item(listing)),
            ...(shown.length || !this.#loaded ? [] : [h("li.plugin-none", {}, "No plugin matches")]),
        );
        const current = shown.find((listing) => listing.id === this.#selected);
        detail.replaceChildren(this.#problem ? this.failed() : current ? this.page(current) : this.empty());
    }

    item(listing) {
        const [label] = STANDINGS[listing.standing];
        return h(
            `li.plugin-item.listing.${listing.standing}`,
            {
                role: "option",
                tabindex: "0",
                "aria-selected": String(listing.id === this.#selected),
                onclick: () => this.select(listing.id),
                onkeydown: (e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), this.select(listing.id)),
            },
            badge(listing),
            h("span.plugin-item-name", {}, listing.name),
            h("span.plugin-item-version", {}, listing.version),
            h("span.plugin-state", { title: label, "aria-label": label }),
        );
    }

    action(listing) {
        const [label, verb] = STANDINGS[listing.standing];
        if (!verb) return h("span.plugin-standing", {}, label);
        const busy = this.#busy === listing.id;
        return h(
            "button.tool.primary",
            { type: "button", disabled: Boolean(this.#busy), onclick: () => this.get(listing) },
            busy ? `${verb === "Update" ? "Updating" : "Installing"}…` : verb,
        );
    }

    page(listing) {
        const meta = [listing.author, listing.license, listing.api && `API ${listing.api}`].filter(Boolean);
        return h(
            "div.plugin-page",
            {},
            h(
                "header.plugin-head",
                {},
                badge(listing),
                h(
                    "div.plugin-title",
                    {},
                    h("strong", {}, listing.name, h("span.plugin-version", {}, listing.version)),
                    meta.length > 0 && h("span", {}, meta.join(" · ")),
                ),
                h(
                    "div.plugin-actions",
                    {},
                    listing.installed &&
                        listing.standing !== "installed" &&
                        h("span.plugin-standing", {}, `${listing.installed} installed`),
                    this.action(listing),
                ),
            ),
            listing.description && h("p.plugin-text", {}, listing.description),
            listing.screenshots.length > 0 &&
                h(
                    "div.plugin-shots",
                    { role: "group", "aria-label": `Screenshots of ${listing.name}` },
                    ...listing.screenshots.map((src) => h("img.plugin-shot", { src, alt: "", loading: "lazy" })),
                ),
            h(
                "section.plugin-section",
                { "aria-label": "Permissions" },
                h("h3.plugin-section-title", {}, "Permissions"),
                listing.capabilities.length
                    ? h(
                          "dl.plugin-facts",
                          {},
                          ...listing.capabilities.flatMap((capability) => [
                              h("dt", {}, capability.title),
                              h("dd", {}, capability.description),
                          ]),
                      )
                    : h("p.plugin-hint", {}, "Runs in the script sandbox and asks for nothing."),
                listing.capabilities.length > 0 &&
                    h(
                        "p.plugin-hint",
                        {},
                        "Each one is asked after installing, and nothing is granted until you allow it.",
                    ),
            ),
            h(
                "section.plugin-section",
                { "aria-label": "About" },
                h("h3.plugin-section-title", {}, "About"),
                h(
                    "dl.plugin-facts",
                    {},
                    listing.category && [h("dt", {}, "Category"), h("dd", {}, listing.category)],
                    listing.keywords.length > 0 && [h("dt", {}, "Keywords"), h("dd", {}, listing.keywords.join(", "))],
                    /^https?:\/\//.test(listing.homepage) && [
                        h("dt", {}, "Homepage"),
                        h(
                            "dd",
                            {},
                            h("a", { href: listing.homepage, target: "_blank", rel: "noreferrer" }, listing.homepage),
                        ),
                    ],
                    h("dt", {}, "Checksum"),
                    h("dd", {}, h("code", {}, listing.sha256)),
                ),
            ),
        );
    }

    empty() {
        return h(
            "div.plugin-empty",
            {},
            h("strong", {}, this.#loaded ? "Nothing to show" : "Reading the catalog…"),
            this.#loaded && h("p", {}, "Clear the search or pick another category."),
        );
    }

    failed() {
        return h(
            "div.plugin-empty",
            {},
            h("strong", {}, "The catalog could not be read"),
            h("p", {}, this.#problem),
            h("p", {}, "Check the connection, or give the address of another index.json below."),
            h("button.tool", { type: "button", onclick: () => this.load(true) }, "Try again"),
        );
    }

    footer() {
        return h(
            "div.plugin-catalog-address",
            { role: "group", "aria-label": "Catalog address" },
            h("span", {}, "Catalog"),
            this.address,
            h("button.tool", { type: "button", onclick: () => this.point(this.address.value) }, "Use"),
            this.#address !== this.#fallback &&
                h("button.tool", { type: "button", onclick: () => this.point(this.#fallback) }, "Default"),
        );
    }
}
