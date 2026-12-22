import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { actions } from "./actions.js";

class VersionActions {
    #dialog = null;

    attach(dialog) {
        this.#dialog = dialog;
        store.on("active", () => this.load());
    }

    async load(id = store.active) {
        store.set({ versions: id === null ? [] : await call("versions.list", { id }).catch(() => []) });
    }

    async save(name = "") {
        const id = store.active;
        if (id === null) return;
        const saved = await call("versions.save", { id, name });
        toasts.show(`Saved ${saved.version.label}`);
        await this.load(id);
    }

    async restore(version) {
        const { path } = await call("versions.restore", { id: store.active, version: version.id });
        await actions.openPath(path);
    }

    async remove(version) {
        const id = store.active;
        await call("versions.remove", { id, version: version.id });
        toasts.show(`Removed ${version.label}`);
        await this.load(id);
    }

    compare(before, after = { dataset: store.active }) {
        const latest = store.versions[0];
        const fallback = latest ? { dataset: store.active, version: latest.id } : { dataset: store.active };
        return this.#dialog.open(before ?? fallback, after);
    }
}

export const versions = new VersionActions();
