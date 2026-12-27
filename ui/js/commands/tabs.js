import { store } from "../core/store.js";

const MODES = ["table", "chart", "pivot", "board", "insights", "models", "canvas"];

let issued = 0;

export class Tab {
    constructor(dataset, mode = "table", chart = null) {
        this.key = ++issued;
        this.dataset = dataset;
        this.mode = MODES.includes(mode) ? mode : "table";
        this.chart = chart?.family ? structuredClone(chart) : null;
    }

    saved() {
        return { dataset: this.dataset, mode: this.mode, chart: this.chart };
    }
}

class Tabs {
    #switching = false;
    #actions = null;

    start(actions) {
        this.#actions = actions;
        store.on("active", () => this.follow());
        store.on("mode", () => this.capture());
        store.on("chart", () => this.capture());
        store.on("datasets", () => this.prune());
        this.follow();
    }

    get current() {
        return store.tabs.find((t) => t.key === store.tab) ?? null;
    }

    index() {
        return store.tabs.findIndex((t) => t.key === store.tab);
    }

    publish(tabs, tab = store.tab) {
        store.set({ tabs, tab });
    }

    follow() {
        if (this.#switching || store.active === null || this.current?.dataset === store.active) return;
        const found = store.tabs.find((t) => t.dataset === store.active);
        found ? this.publish(store.tabs, found.key) : this.add(new Tab(store.active, store.mode, store.chart));
    }

    capture() {
        const tab = this.current;
        if (this.#switching || !tab || tab.dataset !== store.active) return;
        tab.mode = store.mode;
        tab.chart = store.chart.family ? structuredClone(store.chart) : null;
        this.publish([...store.tabs]);
    }

    prune() {
        const open = new Set(store.datasets.map((d) => d.id));
        const kept = store.tabs.filter((t) => open.has(t.dataset));
        kept.length === store.tabs.length ||
            this.publish(kept, kept.some((t) => t.key === store.tab) ? store.tab : null);
    }

    add(tab, at = this.index() + 1) {
        const tabs = [...store.tabs];
        tabs.splice(at || tabs.length, 0, tab);
        this.publish(tabs, tab.key);
        return tab;
    }

    async select(key) {
        const tab = store.tabs.find((t) => t.key === key);
        if (!tab) return;
        this.#switching = true;
        try {
            this.publish(store.tabs, key);
            store.active === tab.dataset || (await this.#actions.activate(tab.dataset));
            tab.chart && store.set({ chart: structuredClone(tab.chart) });
            store.set({ mode: tab.mode });
        } finally {
            this.#switching = false;
        }
        this.capture();
    }

    open() {
        if (store.active === null) return Promise.resolve();
        const tab = this.add(new Tab(store.active, store.mode, store.chart));
        return this.select(tab.key);
    }

    async close(key = store.tab) {
        const at = store.tabs.findIndex((t) => t.key === key);
        if (at === -1) return;
        const tabs = store.tabs.filter((t) => t.key !== key);
        if (key !== store.tab) return this.publish(tabs);
        const next = tabs[Math.min(at, tabs.length - 1)];
        this.publish(tabs, null);
        next ? await this.select(next.key) : await this.#actions.activate(null);
    }

    step(by) {
        const count = store.tabs.length;
        return count > 1 ? this.select(store.tabs[(this.index() + by + count) % count].key) : Promise.resolve();
    }

    move(key, at) {
        const tabs = [...store.tabs];
        const from = tabs.findIndex((t) => t.key === key);
        if (from === -1) return;
        const [moved] = tabs.splice(from, 1);
        tabs.splice(at > from ? at - 1 : at, 0, moved);
        this.publish(tabs);
    }

    saved() {
        return { tabs: store.tabs.map((t) => t.saved()), tab: this.index() === -1 ? null : this.index() };
    }

    async restore(saved = [], selected = null) {
        if (!saved.length) return;
        const tabs = saved.map((t) => new Tab(t.dataset, t.mode, t.chart));
        this.publish(tabs, null);
        await this.select((tabs[selected] ?? tabs[0]).key);
    }

    reset() {
        this.publish([], null);
    }
}

export const tabs = new Tabs();
