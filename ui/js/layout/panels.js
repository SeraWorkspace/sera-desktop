import { h, icon } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { ActivityPanel } from "../views/activity.js";
import { CachePanel } from "../views/cache.js";
import { ExplorerPanel } from "../views/explorer.js";
import { Inspector } from "../views/inspector.js";
import { LivePanel } from "../views/live.js";
import { ProcessPanel } from "../views/processes.js";
import { ScriptPanel } from "../views/scripts.js";
import { Sidebar } from "../views/sidebar.js";
import { layout } from "./layout.js";
import { draggable } from "./sortable.js";

export class Panel {
    #section = null;

    constructor(id, title, View) {
        this.id = id;
        this.title = title;
        this.View = View;
    }

    get section() {
        if (!this.#section) {
            const body = h("div.panel-body");
            const header = h(
                "header.panel-header",
                {
                    title: "Click to collapse, drag to move",
                    onclick: (event) => event.target.closest("button") || layout.fold(this.id),
                },
                h("span.grip", {}, icon("grip")),
                h("span.panel-title", {}, this.title),
                h(
                    "button.fold",
                    { title: "Collapse", "aria-label": `Collapse ${this.title}`, onclick: () => layout.fold(this.id) },
                    icon("chevron"),
                ),
            );
            this.#section = h("section.panel", { dataset: { panel: this.id } }, header, body);
            draggable(this.#section, "panel", this.id, header);
            new this.View(body).mount();
        }
        return this.#section;
    }
}

export const panels = new Registry();

panels.register(new Panel("datasets", "Datasets", Sidebar));
panels.register(new Panel("processes", "Processes", ProcessPanel));
panels.register(new Panel("scripts", "Scripts", ScriptPanel));
panels.register(new Panel("cache", "Cache", CachePanel));
panels.register(new Panel("inspector", "Inspector", Inspector));
panels.register(new Panel("explorer", "Explorer", ExplorerPanel));
panels.register(new Panel("activity", "Activity", ActivityPanel));
panels.register(new Panel("live", "Live session", LivePanel));
