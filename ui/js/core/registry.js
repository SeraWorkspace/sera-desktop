export class Registry {
    #items = new Map();

    register(item) {
        if (this.#items.has(item.id)) {
            throw new Error(`${item.id} is already registered`);
        }
        this.#items.set(item.id, item);
        return item;
    }

    replace(items) {
        this.#items = new Map(items.map((item) => [item.id, item]));
        return this;
    }

    get(id) {
        return this.#items.get(id);
    }

    has(id) {
        return this.#items.has(id);
    }

    all() {
        return [...this.#items.values()];
    }
}
