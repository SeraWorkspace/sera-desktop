import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "../views/toast.js";
import { actions } from "./actions.js";
import { loading } from "./loading.js";

const FOLDERS = "combine.folders";

class CombineActions {
    dialog = null;

    attach(dialog) {
        this.dialog = dialog;
    }

    folders() {
        return preferences.get(FOLDERS, {});
    }

    folderOf(dataset = store.dataset) {
        return dataset ? this.folders()[dataset.path] : undefined;
    }

    async adopt(dataset, message) {
        await actions.refresh();
        await actions.activate(dataset.id);
        store.set({ mode: "table" });
        toasts.show(message);
    }

    async join() {
        const made = await this.dialog.ask().catch((error) => {
            toasts.show(String(error?.message ?? error), "error");
            return null;
        });
        if (!made) return;
        const rows = made.dataset.rows.toLocaleString();
        await this.adopt(
            made.dataset,
            made.side ? `${made.dataset.name} · ${rows} rows without a match` : `${made.dataset.name} · ${rows} rows`,
        );
    }

    async append(folder) {
        const made = await loading.run(folder.split(/[\\/]/).pop(), () => call("combine.folder", { path: folder }));
        preferences.set(FOLDERS, { ...this.folders(), [made.dataset.path]: folder });
        await this.adopt(
            made.dataset,
            `${made.files.length} files appended · ${made.dataset.rows.toLocaleString()} rows`,
        );
        return made;
    }

    async openFolder() {
        const folder = await dialog().open({ directory: true, multiple: false });
        folder && (await this.append(folder));
    }

    async refresh() {
        const folder = this.folderOf();
        const previous = store.active;
        if (!folder) return;
        const made = await this.append(folder);
        made.dataset.id !== previous && (await call("datasets.close", { id: previous }), await actions.refresh());
    }
}

export const combine = new CombineActions();
