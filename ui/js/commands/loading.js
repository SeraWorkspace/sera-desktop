import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const POLL = 150;
const CANCELLED = "opening was cancelled";

class Loading {
    #count = 0;

    async run(name, work) {
        const ticket = `load-${++this.#count}`;
        const update = (state) =>
            store.loading?.ticket === ticket && store.set({ loading: { ...store.loading, ...state } });
        store.set({ loading: { ticket, name, read: 0, total: 0 } });
        const timer = setInterval(
            () => call("datasets.progress", { ticket }).then((state) => state && update(state)),
            POLL,
        );
        try {
            return await work(ticket);
        } finally {
            clearInterval(timer);
            store.loading?.ticket === ticket && store.set({ loading: null });
        }
    }

    cancel() {
        const ticket = store.loading?.ticket;
        return ticket ? call("datasets.cancel", { ticket }) : Promise.resolve(false);
    }

    cancelled(error) {
        return String(error?.message ?? error).includes(CANCELLED);
    }
}

export const loading = new Loading();
