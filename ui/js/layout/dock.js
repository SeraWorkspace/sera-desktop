import { layout } from "./layout.js";
import { panels } from "./panels.js";
import { droppable } from "./sortable.js";

export class Dock {
    constructor(root, name) {
        this.root = root;
        this.name = name;
        droppable(root, "panel", ".panel", "y", (id, at) => layout.move(id, name, at));
        layout.on("docks", () => this.render());
        layout.on("sizes", () => this.size());
    }

    size() {
        document.documentElement.style.setProperty(`--dock-${this.name}`, `${layout.state.sizes[this.name]}px`);
    }

    render() {
        const ids = layout.state.docks[this.name];
        const sections = ids.map((id) => panels.get(id).section);
        sections.forEach((section) => {
            const folded = layout.folded(section.dataset.panel);
            section.classList.toggle("folded", folded);
            section.querySelector("button.fold")?.setAttribute("aria-expanded", String(!folded));
        });
        this.root.replaceChildren(...sections);
        this.root.classList.toggle("empty", ids.length === 0);
        this.root.classList.toggle(
            "stacked",
            ids.some((id) => !layout.folded(id)),
        );
        this.size();
        return this;
    }
}
