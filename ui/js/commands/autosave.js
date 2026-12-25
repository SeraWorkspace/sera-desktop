import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { board } from "./board.js";
import { space } from "./canvas.js";
import { tabs } from "./tabs.js";

const DELAY = 3000;
const WATCHED = [
    "datasets",
    "active",
    "chart",
    "revision",
    "project",
    "tabs",
    "tab",
    "themes",
    "board",
    "boardFilter",
    "canvas",
];

class Autosave {
    #timer = 0;

    start() {
        WATCHED.forEach((key) => store.on(key, () => this.schedule()));
        this.schedule();
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.save(), DELAY);
    }

    save() {
        if (store.live.mode === "guest") return Promise.resolve();
        return call("recovery.save", {
            active: store.active,
            chart: store.chart,
            project: store.project?.path ?? null,
            themes: store.themes,
            board: board.saved(),
            filters: store.boardFilter,
            canvas: space.saved(),
            ...tabs.saved(),
        }).catch(() => {});
    }
}

export const autosave = new Autosave();
