import { call, dialog } from "../core/ipc.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";

const TICK = 500;

class StreamActions {
    #timer = null;
    #busy = false;
    dialog = null;

    get active() {
        return store.streams.find((stream) => stream.dataset === store.active) ?? null;
    }

    async start(actions) {
        const stream = await this.dialog.ask();
        if (!stream) return;
        await actions.openPath(stream.path);
        const dataset = store.active;
        store.set({ streams: [...store.streams, { ...stream, dataset }] });
        toasts.show(`Streaming ${stream.target} · ${stream.lines} lines so far`);
        this.#timer ??= setInterval(() => this.tick(actions), TICK);
    }

    async tick(actions) {
        if (this.#busy) return;
        this.#busy = true;
        try {
            const streams = await Promise.all(
                store.streams.map((stream) =>
                    call("streams.poll", { id: stream.id, dataset: stream.dataset })
                        .then((state) => ({ ...stream, ...state, dataset: stream.dataset }))
                        .catch(() => ({ ...stream, running: false })),
                ),
            );
            store.set({ streams });
            streams.some((stream) => stream.changed && stream.dataset === store.active) && (await actions.reload());
            streams.every((stream) => !stream.running) && this.idle();
        } finally {
            this.#busy = false;
        }
    }

    idle() {
        clearInterval(this.#timer);
        this.#timer = null;
    }

    async stop() {
        const stream = this.active;
        if (!stream) return;
        const state = await call("streams.stop", { id: stream.id });
        store.set({ streams: store.streams.map((s) => (s.id === stream.id ? { ...s, ...state, running: false } : s)) });
        toasts.show(`Stopped ${stream.target} · ${state.lines} lines recorded`);
    }

    async save() {
        const stream = this.active;
        if (!stream) return;
        const extension = stream.path.split(".").pop();
        const path = await dialog().save({
            defaultPath: stream.path.split(/[\\/]/).pop(),
            filters: [{ name: "Recording", extensions: [extension] }],
        });
        if (!path) return;
        const saved = await call("streams.save", { id: stream.id, path });
        toasts.show(`Saved the recording to ${saved.path} · ${bytes(saved.bytes)}`);
    }

    forget(dataset) {
        const stream = store.streams.find((s) => s.dataset === dataset);
        if (!stream) return;
        call("streams.forget", { id: stream.id }).catch(() => {});
        store.set({ streams: store.streams.filter((s) => s.id !== stream.id) });
    }
}

export const streams = new StreamActions();
