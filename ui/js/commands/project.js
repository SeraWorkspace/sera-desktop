import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { history } from "./history.js";
import { board } from "./board.js";
import { space } from "./canvas.js";
import { tabs } from "./tabs.js";

export const EXTENSION = "sera";

const FILTERS = [{ name: "Sera project", extensions: [EXTENSION] }];

const named = (path) =>
    path
        .split(/[\\/]/)
        .pop()
        .replace(/\.sera$/i, "");

class Project {
    strict = false;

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
        const saved = await call("project.save", {
            path,
            active: store.active,
            chart: store.chart,
            themes: store.themes,
            board: board.saved(),
            filters: store.boardFilter,
            canvas: space.saved(),
            ...tabs.saved(),
        });
        this.adopt(saved.path);
        toasts.show(`Saved ${store.project.name} · ${saved.datasets} dataset${saved.datasets === 1 ? "" : "s"}`);
    }

    async locate(entry) {
        const name = String(entry.path ?? "")
            .split(/[\\/]/)
            .pop();
        const extension = name.includes(".") ? name.split(".").pop() : null;
        const picked = await dialog().open({
            title: `Locate ${name || "a missing file"}`,
            multiple: false,
            directory: false,
            filters: extension ? [{ name, extensions: [extension] }] : [],
        });
        if (!picked) return false;
        const dataset = await call("datasets.open", { path: picked, section: entry.section });
        entry.pipeline?.steps?.length && (await call("scripts.set", { id: dataset.id, pipeline: entry.pipeline }));
        entry.processes?.length && (await call("processes.set", { id: dataset.id, processes: entry.processes }));
        for (const [column, format] of Object.entries(entry.formats ?? {}))
            await call("formats.set", { id: dataset.id, column, format });
        return true;
    }

    async relink(missing) {
        const named = missing.filter((m) => m.path).map((m) => m.path);
        if (this.strict && named.length) throw new Error(`missing data files: ${named.join(", ")}`);

        let located = 0;
        for (const entry of missing.filter((m) => m.path)) located += (await this.locate(entry)) ? 1 : 0;
        return located;
    }

    async open(path, actions) {
        const previous = store.datasets.map((d) => d.id);
        const opened = await call("project.open", { path });
        previous.forEach((id) => history.forget(id));
        this.adopt(opened.path);
        await this.settle(opened, actions, true);
    }

    async recover(actions) {
        const opened = await call("recovery.restore");
        opened.project ? this.adopt(opened.project) : store.set({ project: null });
        await this.settle(opened, actions, Boolean(opened.project));
    }

    async settle(opened, actions, saved, quiet = false) {
        const located = await this.relink(opened.missing);
        await actions.refresh();
        await actions.activate(opened.active ?? store.datasets[0]?.id ?? null);
        store.set({ themes: opened.themes ?? [] });
        board.restore(opened.board);
        store.set({ boardFilter: opened.filters ?? [] });
        await space.restore(opened.canvas);
        opened.chart?.family && store.setChart(opened.chart);
        store.set({ mode: opened.chart?.family ? "chart" : "table" });
        await tabs.restore(opened.tabs, opened.tab);
        const moved = opened.relinked.length + located;
        moved && saved && (await this.save());
        const lost = opened.missing.length - located;
        const name = store.project?.name ?? "the last session";
        if (quiet) return;
        lost
            ? toasts.show(`${lost} file${lost === 1 ? " is" : "s are"} still missing from ${name}`, "error")
            : toasts.show(
                  moved ? `Opened ${name} · ${moved} moved file${moved === 1 ? "" : "s"} relinked` : `Opened ${name}`,
              );
    }
}

export const project = new Project();
