import { store } from "../core/store.js";

const DEPTH = 100;

class History {
    #past = new Map();
    #future = new Map();

    stack(stacks) {
        stacks.has(store.active) || stacks.set(store.active, []);
        return stacks.get(store.active);
    }

    notify() {
        store.set({
            history: {
                undo: (this.#past.get(store.active)?.length ?? 0) > 0,
                redo: (this.#future.get(store.active)?.length ?? 0) > 0,
            },
        });
    }

    record(previous) {
        const past = this.stack(this.#past);
        past.push(previous);
        past.length > DEPTH && past.shift();
        this.#future.set(store.active, []);
        this.notify();
    }

    take(from, to) {
        const list = this.stack(from).pop();
        if (!list) return null;
        this.stack(to).push(store.processes);
        this.notify();
        return list;
    }

    undo() {
        return this.take(this.#past, this.#future);
    }

    redo() {
        return this.take(this.#future, this.#past);
    }

    forget(id) {
        this.#past.delete(id);
        this.#future.delete(id);
        this.notify();
    }
}

export const history = new History();
