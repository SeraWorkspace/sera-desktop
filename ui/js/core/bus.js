export class Bus {
    #listeners = new Map();

    on(topic, listener) {
        const listeners = this.#listeners.get(topic) ?? new Set();
        listeners.add(listener);
        this.#listeners.set(topic, listeners);
        return () => listeners.delete(listener);
    }

    emit(topic, payload) {
        this.#listeners.get(topic)?.forEach((listener) => listener(payload));
    }
}
