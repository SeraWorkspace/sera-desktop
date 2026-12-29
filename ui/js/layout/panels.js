import { h, icon } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { ActivityPanel } from "../views/activity.js";
import { CachePanel } from "../views/cache.js";
import { CodePanel } from "../views/code-panel.js";
import { VersionsPanel } from "../views/versions.js";
import { RunsPanel } from "../views/runs.js";
import { TimelinePanel } from "../views/timeline.js";
import { ExplorerPanel } from "../views/explorer.js";
import { Inspector } from "../views/inspector.js";
import { LivePanel } from "../views/live.js";
import { ProcessPanel } from "../views/processes.js";
import { ScriptPanel } from "../views/scripts.js";
import { Sidebar } from "../views/sidebar.js";
import { layout } from "./layout.js";
import { draggable, movable } from "./sortable.js";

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
            movable(header, this.moves(), () => this.#section.querySelector("button.fold"));
            new this.View(body).mount();
        }
        return this.#section;
    }

    shift(by) {
        const dock = layout.dockOf(this.id);
        const at = layout.state.docks[dock].indexOf(this.id);
        layout.move(this.id, dock, Math.max(0, at + by));
    }

    moves() {
        return new Map([
            ["Alt+ArrowUp", () => this.shift(-1)],
            ["Alt+ArrowDown", () => this.shift(1)],
            ["Alt+ArrowLeft", () => layout.move(this.id, "left", layout.state.docks.left.length)],
            ["Alt+ArrowRight", () => layout.move(this.id, "right", layout.state.docks.right.length)],
        ]);
    }
}

export const panels = new Registry();

panels.register(new Panel("datasets", "Datasets", Sidebar));
panels.register(new Panel("processes", "Processes", ProcessPanel));
panels.register(new Panel("code", "Code", CodePanel));
panels.register(new Panel("scripts", "Scripts", ScriptPanel));
panels.register(new Panel("cache", "Cache", CachePanel));
panels.register(new Panel("inspector", "Inspector", Inspector));
panels.register(new Panel("explorer", "Explorer", ExplorerPanel));
panels.register(new Panel("versions", "Versions", VersionsPanel));
panels.register(new Panel("runs", "Runs", RunsPanel));
panels.register(new Panel("timeline", "Time machine", TimelinePanel));
panels.register(new Panel("activity", "Activity", ActivityPanel));
panels.register(new Panel("live", "Live session", LivePanel));
