import { h } from "../core/dom.js";
import { layout } from "./layout.js";
import { panels } from "./panels.js";
import { droppable } from "./sortable.js";
import { Divider } from "./splitter.js";

export class Dock {
    constructor(root, name) {
        this.root = root;
        this.name = name;
        droppable(root, "panel", ".panel", "y", (id, at) => layout.move(id, name, at));
        layout.on("docks", () => this.render());
        layout.on("sizes", () => this.size());
        layout.on("weights", () => this.weigh());
    }

    size() {
        document.documentElement.style.setProperty(`--dock-${this.name}`, `${layout.state.sizes[this.name]}px`);
    }

    weigh() {
        this.root
            .querySelectorAll(":scope > .panel")
            .forEach((section) => section.style.setProperty("--weight", layout.weight(section.dataset.panel)));
    }

    divider(above, below) {
        const node = h("div.panel-divider", {
            role: "separator",
            "aria-orientation": "horizontal",
            title: "Drag to resize, double-click to reset",
        });
        new Divider(node, above, below);
        return node;
    }

    render() {
        const ids = layout.state.docks[this.name];
        const open = ids.filter((id) => !layout.folded(id));
        const sections = ids.map((id) => panels.get(id).section);
        sections.forEach((section) => {
            const folded = layout.folded(section.dataset.panel);
            section.classList.toggle("folded", folded);
            section.querySelector("button.fold")?.setAttribute("aria-expanded", String(!folded));
        });
        this.root.replaceChildren(
            ...sections.flatMap((section, i) => {
                const next = ids[i + 1];
                const both = open.includes(ids[i]) && open.includes(next);
                return both ? [section, this.divider(ids[i], next)] : [section];
            }),
        );
        this.root.classList.toggle("empty", ids.length === 0);
        this.root.classList.toggle("stacked", open.length > 0);
        this.size();
        this.weigh();
        return this;
    }
}
