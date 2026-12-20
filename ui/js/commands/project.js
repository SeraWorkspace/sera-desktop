import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { history } from "./history.js";

export const EXTENSION = "sera";

const FILTERS = [{ name: "Sera project", extensions: [EXTENSION] }];

const named = (path) =>
    path
        .split(/[\\/]/)
        .pop()
        .replace(/\.sera$/i, "");

class Project {
    is(path) {
        return path.toLowerCase().endsWith(`.${EXTENSION}`);
    }

    adopt(path) {
        store.set({ project: { path, name: named(path) } });
        document.title = `${named(path)} · Sera Desktop`;
    }

    async save(as = false) {
        const path =
            (!as && store.project?.path) ||
            (await dialog().save({
                defaultPath: `${store.project?.name ?? store.dataset?.name.replace(/\.\w+$/, "") ?? "project"}.${EXTENSION}`,
                filters: FILTERS,
            }));
        if (!path) return;
        const saved = await call("project.save", { path, active: store.active, chart: store.chart });
        this.adopt(saved.path);
        toasts.show(`Saved ${store.project.name} · ${saved.datasets} dataset${saved.datasets === 1 ? "" : "s"}`);
    }

    async open(path, actions) {
        const previous = store.datasets.map((d) => d.id);
        const opened = await call("project.open", { path });
        previous.forEach((id) => history.forget(id));
        this.adopt(opened.path);
        await actions.refresh();
        await actions.activate(opened.active);
        opened.chart?.family && store.setChart(opened.chart);
        store.set({ mode: opened.chart?.family ? "chart" : "table" });
        opened.missing.length
            ? toasts.show(
                  `${opened.missing.length} file${opened.missing.length === 1 ? "" : "s"} could not be found: ${opened.missing.map((m) => m.path ?? m.reason).join(", ")}`,
                  "error",
              )
            : toasts.show(`Opened ${store.project.name}`);
    }
}

export const project = new Project();
