import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const DELAY = 3000;
const WATCHED = ["datasets", "active", "chart", "revision", "project"];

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
        return call("recovery.save", {
            active: store.active,
            chart: store.chart,
            project: store.project?.path ?? null,
        }).catch(() => {});
    }
}

export const autosave = new Autosave();
