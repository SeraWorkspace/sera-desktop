import { call, dialog } from "../core/ipc.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { Capture } from "../engine/capture.js";
import { languages } from "../engine/code.js";
import { families } from "../engine/families.js";
import { wardrobe } from "../engine/appearance.js";
import { Theme } from "../engine/themes.js";
import { layout } from "../layout/layout.js";
import { preferences } from "../layout/preferences.js";
import { choose } from "../views/builder.js";
import { history } from "./history.js";
import { journal } from "./journal.js";
import { loading } from "./loading.js";
import { looks } from "./looks.js";
import { processes } from "./processes.js";
import { scripts } from "./scripts.js";
import { streams } from "./streams.js";
import { EXTENSION, project } from "./project.js";
import { EXTENSION as NOTEBOOK, notebooks } from "./notebooks.js";
import { toasts } from "../views/toast.js";
import { paints } from "./paints.js";

const cell = (value) => {
    const text = value === null || value === undefined ? "" : String(value);
    return /[",\n\r]/.test(text) ? `"${text.replace(/"/g, '""')}"` : text;
};

const csv = (columns) => {
    const names = Object.keys(columns);
    const rows = Math.max(...names.map((name) => columns[name].length));
    return [names, ...Array.from({ length: rows }, (_, row) => names.map((name) => columns[name][row]))]
        .map((values) => values.map(cell).join(","))
        .join("\n");
};

const signature = ({ name, args }) => `${name}:${JSON.stringify(args ?? {})}`;

class Actions {
    async refresh() {
        const [datasets, usage] = await Promise.all([call("datasets.list"), call("app.usage")]);
        store.set({ datasets, usage });
    }

    async reload() {
        await this.refresh();
        const id = store.active;
        if (id === null) return;
        if (!store.datasets.some((d) => d.id === id)) return this.activate(store.datasets.at(-1)?.id ?? null);
        const [schema, suggestions] = await Promise.all([
            call("table.schema", { id }),
            call("charts.suggest", { id }),
            processes.load(id),
            looks.load(id),
            paints.load(id),
            scripts.load(id),
        ]);
        store.set({ schema, suggestions, revision: store.revision + 1, rendered: "" });
        store.setChart({});
    }

    async open() {
        const picked = await dialog().open({
            multiple: true,
            directory: false,
            filters: [
                {
                    name: "Data, project or notebook",
                    extensions: [...(store.info?.extensions ?? ["csv"]), EXTENSION, NOTEBOOK],
                },
                { name: "Sera project", extensions: [EXTENSION] },
                { name: "Jupyter notebook", extensions: [NOTEBOOK] },
            ],
        });
        const paths = [picked ?? []].flat();
        for (const path of paths) await this.openPath(path);
    }

    async openPath(path, section) {
        if (project.is(path)) return project.open(path, this);
        if (notebooks.is(path)) return notebooks.open(path);
        const started = performance.now();
        const name = [path.split(/[\\/]/).pop(), section].filter(Boolean).join(" › ");
        const dataset = await loading
            .run(name, (ticket) => call("datasets.open", { path, section, ticket }))
            .catch((error) => {
                if (!loading.cancelled(error)) throw error;
                toasts.show(`Stopped opening ${name}`);
                return null;
            });
        if (!dataset) return;
        if (dataset.sections) {
            const picked = await this.sections.ask(path, dataset);
            for (const section of picked) await this.openPath(path, section);
            return;
        }
        await this.refresh();
        await this.activate(dataset.id);
        store.mode === "notebook" && store.set({ mode: "table" });
        toasts.show(
            `${dataset.name} · ${dataset.rows.toLocaleString()} rows in ${Math.round(performance.now() - started)} ms`,
        );
    }

    async openUrl() {
        const downloaded = await this.urls.ask();
        downloaded && (await this.openPath(downloaded.path));
    }

    async connect() {
        const path = await this.connections.ask();
        path && (await this.openPath(path));
    }

    async paste(text) {
        const dataset = await call("datasets.paste", { text });
        await this.refresh();
        await this.activate(dataset.id);
        store.set({ mode: "table" });
        toasts.show(`Pasted ${dataset.rows.toLocaleString()} rows × ${dataset.columns} columns`);
    }

    async chartFrom(source, origin = null) {
        const read = languages.get("python").read(source);
        const family = families.get(read.family);
        if (!family) throw new Error(`sp.${read.family} is not a chart type the studio draws`);
        const brand = new Set(new Theme(store.brand ?? {}).calls().map(signature));
        const { columns, chart } = family.restore({
            ...read,
            methods: read.methods.filter((call) => !brand.has(signature(call))),
        });
        const dataset = await call("datasets.paste", { text: csv(columns), name: chart.title || family.title });
        await this.refresh();
        await this.activate(dataset.id);
        const linked = origin && { ...origin, dataset: dataset.id };
        store.set({
            mode: "chart",
            chart: { theme: store.chart.theme, ...chart, ...(linked ? { origin: linked } : {}) },
        });
        toasts.show(`Opened ${family.title} from code · ${dataset.rows.toLocaleString()} rows`);
    }

    async pasteClipboard() {
        const text = await navigator.clipboard?.readText?.().catch(() => null);
        text ? await this.paste(text) : toasts.show("Press Ctrl+V anywhere outside a text field to paste a table");
    }

    async sample(id) {
        const dataset = await call("samples.open", { id });
        await this.refresh();
        await this.activate(dataset.id);
        store.set({ mode: "chart" });
    }

    async activate(id) {
        if (id === null) {
            store.set({
                active: null,
                schema: [],
                suggestions: [],
                column: null,
                mode: "table",
                processes: [],
                faults: [],
                sourceColumns: [],
            });
            scripts.clear();
            return;
        }
        const [schema, suggestions] = await Promise.all([
            call("table.schema", { id }),
            call("charts.suggest", { id }),
            processes.load(id),
            looks.load(id),
            paints.load(id),
            scripts.load(id),
        ]);
        store.set({ active: id, schema, suggestions, column: schema[0]?.name ?? null, rendered: "" });
        const first = suggestions[0];
        first && choose(first.family, first.variant);
    }

    async adopt(families) {
        store.set({ families });
        const id = store.active;
        if (id === null) return;
        const suggestions = await call("charts.suggest", { id });
        store.set({ suggestions, rendered: "" });
        const kept = families.some((family) => family.id === store.chart.family);
        kept || !suggestions.length ? store.setChart({}) : choose(suggestions[0].family, suggestions[0].variant);
    }

    async close(id) {
        await call("datasets.close", { id });
        history.forget(id);
        streams.forget(id);
        await this.refresh();
        if (store.active === id) await this.activate(store.datasets.at(-1)?.id ?? null);
    }

    async copyChart() {
        const stage = document.querySelector(".chart-stage");
        const size = { width: stage.clientWidth, height: stage.clientHeight, scale: devicePixelRatio || 1 };
        const blob = await new Capture(store.rendered, size).blob();
        await navigator.clipboard.write([new ClipboardItem({ "image/png": blob })]);
        journal.record("chart.copy", store.chart.title || store.chart.family);
        toasts.show(
            `Chart copied · ${Math.round(size.width * size.scale)} × ${Math.round(size.height * size.scale)} px`,
        );
    }

    async exportData() {
        const dataset = store.dataset;
        const formats = await call("table.formats");
        const path = await dialog().save({
            defaultPath: `${dataset.name.replace(/\.\w+$/, "")}.csv`,
            filters: formats.map((format) => ({ name: format.title, extensions: [format.extension] })),
        });
        if (!path) return;
        const saved = await call("table.save", { id: dataset.id, path });
        toasts.show(`Saved ${count(saved.rows)} rows to ${saved.path} · ${bytes(saved.bytes)}`);
    }

    async clearCache() {
        const removed = await call("app.clear");
        await this.refresh();
        toasts.show(`Removed ${removed} cached table${removed === 1 ? "" : "s"} from the disk`);
    }

    cache() {
        const u = store.usage;
        toasts.show(
            `Cache · ${u.entries} tables · ${bytes(u.used)} of ${bytes(u.budget)} · ${u.hits} hits, ${u.misses} misses`,
        );
    }

    theme(next) {
        const system = matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark";
        const theme = next ?? ((document.documentElement.dataset.theme ?? system) === "dark" ? "light" : "dark");
        document.documentElement.dataset.theme = theme;
        next || (preferences.set("theme", theme), wardrobe.mode(theme));
    }

    restoreTheme() {
        const saved = preferences.get("theme", null);
        saved && this.theme(saved);
    }

    reveal(panel, focus) {
        layout.reveal(panel);
        document.querySelector(`[data-panel="${panel}"]`)?.scrollIntoView({ block: "nearest" });
        focus && document.querySelector(focus)?.focus();
    }

    activity() {
        this.reveal("activity", ".activity-search");
    }

    resetLayout() {
        layout.reset();
        toasts.show("Layout reset");
    }
}

export const actions = new Actions();
