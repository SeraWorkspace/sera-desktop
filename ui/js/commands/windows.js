import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { draw } from "../engine/families.js";

const FRAME = "chart:frame";
const SIZE = "chart:size";
const CHANGES = ["rendered", "revision"];
const WATCHED = ["tabs", "datasets", ...CHANGES];

const tauri = () => window.__TAURI__;

class Detached {
    constructor(label, key) {
        this.label = label;
        this.key = key;
        this.width = 0;
        this.height = 0;
        this.drawn = "";
        this.ticket = 0;
    }

    get tab() {
        return store.tabs.find((t) => t.key === this.key) ?? null;
    }

    signature(tab, version) {
        const summary = store.datasets.find((d) => d.id === tab?.dataset) ?? null;
        return JSON.stringify([tab?.chart, summary, this.width, this.height, version]);
    }

    send(payload) {
        return tauri().event.emitTo(this.label, FRAME, {
            theme: document.documentElement.dataset.theme ?? "",
            ...payload,
        });
    }

    async refresh(version) {
        const tab = this.tab;
        const signature = this.signature(tab, version);
        if (!this.width || signature === this.drawn) return;
        this.drawn = signature;
        const ticket = ++this.ticket;
        if (!tab?.chart) return this.send({ title: "Chart", message: "This tab no longer has a chart" });
        const title = store.datasets.find((d) => d.id === tab.dataset)?.name ?? "Chart";
        try {
            const html = await draw(this.width, this.height, tab.dataset, tab.chart);
            ticket === this.ticket && (await this.send({ title, html }));
        } catch (error) {
            ticket === this.ticket && (await this.send({ title, message: String(error?.message ?? error) }));
        }
    }
}

class Windows {
    #open = new Map();
    #issued = 0;
    #version = 0;

    async start() {
        const launch = await call("windows.launch");
        const current = tauri().webviewWindow.getCurrentWebviewWindow();
        await current.listen(SIZE, ({ payload }) => this.resize(payload));
        CHANGES.forEach((key) => store.on(key, () => this.#version++));
        WATCHED.forEach((key) => store.on(key, () => this.refresh()));
        return launch;
    }

    get count() {
        return this.#open.size;
    }

    create(path = null) {
        return call("windows.open", path ? { path } : {});
    }

    detach(key = store.tab) {
        const tab = store.tabs.find((t) => t.key === key);
        if (!tab?.chart) throw new Error("this tab has no chart to open in its own window");
        const found = [...this.#open.values()].find((w) => w.key === key);
        if (found)
            return tauri()
                .window.Window.getByLabel(found.label)
                .then((w) => w?.setFocus());
        const label = `chart-${++this.#issued}`;
        const name = store.datasets.find((d) => d.id === tab.dataset)?.name ?? "Chart";
        const view = new (tauri().webviewWindow.WebviewWindow)(label, {
            url: "chart.html",
            title: `${name} · Sera Desktop`,
            width: 960,
            height: 640,
        });
        this.#open.set(label, new Detached(label, key));
        view.once("tauri://destroyed", () => this.#open.delete(label));
        view.once("tauri://error", () => this.#open.delete(label));
        return Promise.resolve();
    }

    resize({ label, width, height }) {
        const detached = this.#open.get(label);
        if (!detached) return;
        detached.width = Math.max(320, width);
        detached.height = Math.max(240, height);
        detached.refresh(this.#version);
    }

    refresh() {
        this.#open.forEach((detached) => detached.refresh(this.#version));
    }
}

export const windows = new Windows();
