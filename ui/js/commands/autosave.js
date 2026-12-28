import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { snapshot, time } from "./timeline.js";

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
        const state = snapshot();
        return Promise.all([call("recovery.save", state).catch(() => {}), time.record(state, false)]);
    }
}

export const autosave = new Autosave();
