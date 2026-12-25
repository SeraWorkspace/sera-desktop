import { Bus } from "../core/bus.js";
import { preferences } from "./preferences.js";

const KEY = "layout";
export const MIN = 200;
export const MAX = 560;
const WEIGHTS = {
    datasets: 0.6,
    processes: 1,
    scripts: 1,
    cache: 0.7,
    inspector: 1.8,
    explorer: 1.2,
    activity: 1,
    live: 0.8,
};

export const DEFAULT = {
    docks: {
        left: ["datasets", "processes", "code", "scripts", "cache", "live"],
        right: ["inspector", "explorer", "versions", "runs", "timeline", "activity"],
    },
    sizes: { left: 248, right: 320 },
    folded: ["code", "cache", "versions", "runs", "timeline", "activity", "live"],
    toolbar: ["open", "modes", "spacer", "search", "copy", "present", "export", "theme"],
};

function restore(list, order, id) {
    const after = order[order.indexOf(id) - 1];
    list.splice(after === undefined ? 0 : list.indexOf(after) + 1, 0, id);
}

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
        known
            .filter((id) => !placed.includes(id))
            .forEach((id) => {
                const home = Object.keys(DEFAULT.docks).find((dock) => DEFAULT.docks[dock].includes(id));
                restore(this.state.docks[home], DEFAULT.docks[home], id);
            });
        Object.keys(this.state.docks).forEach((dock) => {
            this.state.docks[dock] = this.state.docks[dock].filter(
                (id, i, all) => known.includes(id) && all.indexOf(id) === i,
            );
        });
        const tools = this.state.toolbar.filter((id, i, all) => DEFAULT.toolbar.includes(id) && all.indexOf(id) === i);
        DEFAULT.toolbar.filter((id) => !tools.includes(id)).forEach((id) => restore(tools, DEFAULT.toolbar, id));
        this.state.toolbar = tools;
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

    weight(panel) {
        return this.state.weights?.[panel] ?? WEIGHTS[panel] ?? 1;
    }

    weigh(changes) {
        this.state.weights = { ...this.state.weights, ...changes };
        this.commit("weights");
    }

    unweigh(...ids) {
        this.state.weights = Object.fromEntries(
            Object.entries(this.state.weights ?? {}).filter(([id]) => !ids.includes(id)),
        );
        this.commit("weights");
    }

    fold(panel) {
        const folded = new Set(this.state.folded);
        folded.has(panel) ? folded.delete(panel) : folded.add(panel);
        this.state.folded = [...folded];
        this.commit("docks");
    }

    reveal(panel) {
        this.folded(panel) && this.fold(panel);
    }

    folded(panel) {
        return this.state.folded.includes(panel);
    }

    reset() {
        this.state = structuredClone(DEFAULT);
        this.commit("docks");
        this.emit("toolbar", this.state);
        this.emit("sizes", this.state);
        this.emit("weights", this.state);
    }
}

export const layout = new Layout();
