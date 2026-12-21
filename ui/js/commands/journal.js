import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const DELAY = 1500;

const described = (chart) => {
    const family = store.families.find((f) => f.id === chart.family)?.title ?? chart.family;
    const bound = Object.entries(chart.bindings ?? {})
        .filter(([, column]) => column)
        .map(([role, column]) => `${role}=${column}`)
        .join(", ");
    const methods = (chart.methods ?? []).filter((call) => call.enabled !== false).length;
    return [family, chart.title && `“${chart.title}”`, bound, methods && `${methods} methods`]
        .filter(Boolean)
        .join(" · ");
};

class Journal {
    #timer = 0;
    #seen = { active: null, key: "" };

    start() {
        store.on("chart", () => {
            clearTimeout(this.#timer);
            this.#timer = setTimeout(() => this.settle(), DELAY);
        });
    }

    adopt() {
        this.#seen = { active: store.active, key: JSON.stringify(store.chart) };
    }

    settle() {
        const chart = store.chart;
        const key = JSON.stringify(chart);
        const moved = this.#seen.active !== store.active;
        const changed = key !== this.#seen.key;
        this.#seen = { active: store.active, key };
        !moved && changed && chart.family && this.record("chart.change", described(chart));
    }

    record(kind, detail = "") {
        return call("journal.record", { kind, detail }).catch(() => {});
    }

    list(filter) {
        return call("journal.list", filter);
    }

    kinds() {
        return call("journal.kinds");
    }

    export(path) {
        return call("journal.export", { path });
    }
}

export const journal = new Journal();
