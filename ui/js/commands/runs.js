import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { processes } from "./processes.js";
import { scripts } from "./scripts.js";

class RunActions {
    attach() {
        store.on("active", () => this.load());
    }

    async load(id = store.active) {
        store.set({
            runs: id === null ? [] : await call("captures.list", { id }).catch(() => []),
            replay: null,
        });
    }

    async take(name = "") {
        const id = store.active;
        if (id === null) return;
        const taken = await call("captures.take", { id, name });
        toasts.show(`Recorded ${taken.capture.label}`);
        await this.load(id);
    }

    async compare(run) {
        const id = store.active;
        store.set({ replay: { run: run.id, busy: true } });
        const found = await call("captures.compare", { id, capture: run.id }).catch((error) => ({
            faults: [String(error?.message ?? error)],
            drifts: [],
        }));
        store.active === id && store.set({ replay: { run: run.id, ...found } });
    }

    async use(run) {
        await scripts.apply({ steps: [], ...run.pipeline });
        await processes.apply(run.steps);
        toasts.show(`Applied the steps of ${run.label}`);
    }

    async remove(run) {
        const id = store.active;
        await call("captures.remove", { id, capture: run.id });
        toasts.show(`Removed ${run.label}`);
        await this.load(id);
    }
}

export const runs = new RunActions();
