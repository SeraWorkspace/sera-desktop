import { Bus } from "../core/bus.js";
import { preferences } from "./preferences.js";

const KEY = "layout";
const MIN = 200;
const MAX = 560;

export const DEFAULT = {
    docks: { left: ["datasets", "cache"], right: ["inspector"] },
    sizes: { left: 248, right: 320 },
    folded: ["cache"],
    toolbar: ["open", "modes", "spacer", "search", "export", "theme"],
};

export class Layout extends Bus {
    state = structuredClone(DEFAULT);

    load() {
        const saved = preferences.get(KEY, DEFAULT);
        this.state = { ...structuredClone(DEFAULT), ...saved };
        this.repair();
    }

    repair() {
        const known = DEFAULT.docks.left.concat(DEFAULT.docks.right);
        const placed = Object.values(this.state.docks).flat();
        known.filter((id) => !placed.includes(id)).forEach((id) => this.state.docks.right.push(id));
        Object.keys(this.state.docks).forEach((dock) => {
            this.state.docks[dock] = this.state.docks[dock].filter(
                (id, i, all) => known.includes(id) && all.indexOf(id) === i,
            );
        });
        const tools = DEFAULT.toolbar;
        this.state.toolbar = this.state.toolbar
            .filter((id) => tools.includes(id))
            .concat(tools.filter((id) => !this.state.toolbar.includes(id)));
    }

    commit(topic) {
        preferences.set(KEY, this.state);
        this.emit(topic, this.state);
        this.emit("change", this.state);
    }

    dockOf(panel) {
        return Object.keys(this.state.docks).find((dock) => this.state.docks[dock].includes(panel));
    }

    move(panel, dock, index) {
        const from = this.state.docks[this.dockOf(panel)];
        from.splice(from.indexOf(panel), 1);
        const to = this.state.docks[dock];
        to.splice(Math.min(index, to.length), 0, panel);
        this.commit("docks");
    }

    reorder(tool, index) {
        const order = this.state.toolbar;
        order.splice(order.indexOf(tool), 1);
        order.splice(index, 0, tool);
        this.commit("toolbar");
    }

    resize(dock, width) {
        this.state.sizes[dock] = Math.round(Math.min(MAX, Math.max(MIN, width)));
        this.commit("sizes");
    }

    fold(panel) {
        const folded = new Set(this.state.folded);
        folded.has(panel) ? folded.delete(panel) : folded.add(panel);
        this.state.folded = [...folded];
        this.commit("docks");
    }

    folded(panel) {
        return this.state.folded.includes(panel);
    }

    reset() {
        this.state = structuredClone(DEFAULT);
        this.commit("docks");
        this.emit("toolbar", this.state);
        this.emit("sizes", this.state);
    }
}

export const layout = new Layout();
