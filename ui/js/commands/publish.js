import { call, dialog } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { Capture } from "../engine/capture.js";
import { engine } from "../engine/engine.js";
import { draw, families, recipe } from "../engine/families.js";
import { toasts } from "../views/toast.js";
import { board } from "./board.js";

const SIZE = { width: 960, height: 560 };
const EXPORTING = { exporting: true };
const CHUNK = 512 * 1024;
const ENGINE = { script: "vendor/seraplot-web.js", binary: "vendor/seraplot_bg.wasm" };

const FRAMED = [
    "html,body{margin:0!important;padding:0!important;background:transparent!important}",
    "[role=main]>div{box-shadow:none!important;border-radius:0!important}",
].join("");

const framed = (html) => engine.apply(html, "inject_css", { css: FRAMED });

const datasetName = (id) => store.datasets.find((d) => d.id === id)?.name ?? "";

const stem = (name) => name.replace(/\.\w+$/, "");

function titled(chart, dataset) {
    const family = families.get(chart.family)?.title ?? chart.family;

    return chart.title || `${family} · ${stem(datasetName(dataset))}`;
}

function encode(buffer) {
    const bytes = new Uint8Array(buffer);
    const chunk = 0x8000;
    let text = "";

    for (let at = 0; at < bytes.length; at += chunk) {
        text += String.fromCharCode(...bytes.subarray(at, at + chunk));
    }

    return btoa(text);
}

class Entry {
    constructor(chart, dataset) {
        this.chart = chart;
        this.dataset = dataset;
        this.title = titled(chart, dataset);
    }

    async filtered() {
        return this.chart;
    }
}

class BoardEntry extends Entry {
    async filtered() {
        const schema = await call("table.schema", { id: this.dataset });
        const columns = new Set(schema.map((column) => column.name));

        return board.narrow(this.chart, columns);
    }
}

export class Source {
    constructor(id, title) {
        this.id = id;
        this.title = title;
    }

    charts() {
        return [];
    }

    entry(chart, dataset) {
        return new Entry(chart, dataset);
    }
}

class CurrentChart extends Source {
    charts() {
        const ready = store.chart?.family && store.active !== null;

        return ready ? [this.entry(store.chart, store.active)] : [];
    }
}

class ChartTabs extends Source {
    chart(tab) {
        const live = tab.key === store.tab && store.mode === "chart";

        return live ? store.chart : tab.chart;
    }

    charts() {
        return store.tabs
            .map((tab) => ({ tab, chart: this.chart(tab) }))
            .filter(({ chart }) => chart?.family)
            .map(({ tab, chart }) => this.entry(chart, tab.dataset));
    }
}

class DashboardCharts extends Source {
    entry(chart, dataset) {
        return new BoardEntry(chart, dataset);
    }

    charts() {
        return store.board
            .filter((tile) => tile.chart?.family && !tile.chart.tile)
            .map((tile) => this.entry(tile.chart, tile.dataset));
    }
}

export const sources = new Registry();

sources.register(new CurrentChart("chart", "This chart"));
sources.register(new ChartTabs("tabs", "Every chart tab"));
sources.register(new DashboardCharts("board", "The dashboard charts"));

class Publisher {
    #dialog = null;
    #formats = [];
    #engine = null;

    attach(view) {
        this.#dialog = view;
    }

    async formats() {
        this.#formats.length || (this.#formats = await call("publish.formats"));

        return this.#formats;
    }

    open() {
        return this.#dialog?.open();
    }

    present(written) {
        this.#dialog?.show(written.snippets);
    }

    async piece(entry) {
        const { width, height } = SIZE;
        const { title, dataset } = entry;
        const chart = await entry.filtered();
        const html = framed(await draw(width, height, chart, dataset, EXPORTING));
        const svg = await new Capture(html, { ...SIZE, scale: 1, format: "svg" }).run();
        const made = await recipe(width, height, chart, dataset, EXPORTING);

        return { title, html, svg, recipe: made, width, height };
    }

    async pieces(source) {
        const pieces = [];

        for (const entry of sources.get(source).charts()) {
            pieces.push(await this.piece(entry));
        }

        return pieces;
    }

    async bytes(path) {
        const response = await fetch(path);

        if (!response.ok) {
            throw new Error(
                `the SeraPlot engine ${path} could not be read (${response.status}): publish a snapshot, or reinstall the app`,
            );
        }

        return response.arrayBuffer();
    }

    async engine() {
        this.#engine ??= await this.load();

        return this.#engine;
    }

    async load() {
        const paths = [ENGINE.script, ENGINE.binary];
        const [script, binary] = await Promise.all(paths.map((path) => this.bytes(path)));

        return { script, binary };
    }

    async sizes() {
        const { script, binary } = await this.engine();

        return { script: script.byteLength, binary: binary.byteLength };
    }

    async options({ name, refresh }) {
        const source = refresh?.trim() || null;
        const engine = source ? await this.sizes() : { script: 0, binary: 0 };

        return { name, refresh: source, engine };
    }

    async plan(format, pieces, settings) {
        const options = await this.options(settings);

        return call("publish.plan", { format, pieces, options });
    }

    async target(format, name) {
        const base = name.trim() || "charts";

        if (format === "file") {
            return dialog().save({
                defaultPath: `${base}.html`,
                filters: [{ name: "HTML page", extensions: ["html"] }],
            });
        }

        return dialog().open({ directory: true, multiple: false, title: "Publish into a folder" });
    }

    async stage(stage, part, buffer) {
        for (let at = 0; at < buffer.byteLength; at += CHUNK) {
            const base64 = encode(buffer.slice(at, at + CHUNK));

            await call("publish.stage", { stage, part, at, base64 });
        }
    }

    async bundle(stage, settings) {
        if (!settings.refresh?.trim()) return;

        const { script, binary } = await this.engine();

        await this.stage(stage, "script", script);
        await this.stage(stage, "binary", binary);
    }

    async write(format, pieces, settings, confirmed = null) {
        const target = confirmed?.path ?? (await this.target(format, settings.name));

        if (!target) return null;

        const stage = Date.now().toString(36);

        await this.bundle(stage, settings);

        const args = {
            format,
            pieces,
            target,
            stage,
            replace: confirmed?.conflicts ?? [],
            options: await this.options(settings),
        };
        const written = await call("publish.write", args);

        if (written.conflicts) return written;

        toasts.show(`Published ${written.name}`);

        return written;
    }
}

export const publisher = new Publisher();
