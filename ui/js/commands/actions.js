import { call, dialog, forget } from "../core/ipc.js";
import { bytes } from "../core/format.js";
import { store } from "../core/store.js";
import { choose } from "../views/builder.js";
import { toasts } from "../views/toast.js";

const THEME_KEY = "sera-desktop.theme";

class Actions {
    async refresh() {
        const [datasets, usage] = await Promise.all([call("datasets.list"), call("app.usage")]);
        store.set({ datasets, usage });
    }

    async open() {
        const picked = await dialog().open({
            multiple: true,
            directory: false,
            filters: [{ name: "Data", extensions: store.info?.extensions ?? ["csv"] }],
        });
        const paths = [picked ?? []].flat();
        for (const path of paths) await this.openPath(path);
    }

    async openPath(path) {
        const started = performance.now();
        const dataset = await call("datasets.open", { path });
        await this.refresh();
        await this.activate(dataset.id);
        toasts.show(
            `${dataset.name} · ${dataset.rows.toLocaleString()} rows in ${Math.round(performance.now() - started)} ms`,
        );
    }

    async sample(id) {
        const dataset = await call("samples.open", { id });
        await this.refresh();
        await this.activate(dataset.id);
        store.set({ mode: "chart" });
    }

    async activate(id) {
        if (id === null) {
            store.set({ active: null, schema: [], suggestions: [], column: null, mode: "table" });
            return;
        }
        const [schema, suggestions] = await Promise.all([call("table.schema", { id }), call("charts.suggest", { id })]);
        store.set({ active: id, schema, suggestions, column: schema[0]?.name ?? null, rendered: "" });
        const first = suggestions[0]?.family ?? store.families.find((f) => f.id === "histogram")?.id;
        first && choose(first);
    }

    async close(id) {
        await call("datasets.close", { id });
        forget(id);
        await this.refresh();
        if (store.active === id) await this.activate(store.datasets.at(-1)?.id ?? null);
    }

    async export() {
        const name = (store.chart.title || store.dataset?.name || "chart").replace(/\.\w+$/, "");
        const path = await dialog().save({
            defaultPath: `${name}.html`,
            filters: [{ name: "Interactive HTML", extensions: ["html"] }],
        });
        if (!path) return;
        const saved = await call("export.html", { path, html: store.rendered });
        toasts.show(`Saved ${saved.path} · ${bytes(saved.bytes)}`);
    }

    cache() {
        const u = store.usage;
        toasts.show(
            `Cache · ${u.entries} tables · ${bytes(u.used)} of ${bytes(u.budget)} · ${u.hits} hits, ${u.misses} misses`,
        );
    }

    theme(next) {
        const current =
            document.documentElement.dataset.theme ??
            (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
        const theme = next ?? (current === "dark" ? "light" : "dark");
        document.documentElement.dataset.theme = theme;
        try {
            localStorage.setItem(THEME_KEY, theme);
        } catch {}
    }

    restoreTheme() {
        try {
            const saved = localStorage.getItem(THEME_KEY);
            saved && this.theme(saved);
        } catch {}
    }
}

export const actions = new Actions();
