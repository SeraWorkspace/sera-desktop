import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { families } from "../engine/families.js";
import { tileHtml } from "../engine/tiles.js";
import { COLUMNS } from "./board.js";

const named = (dataset) => store.datasets.find((d) => d.id === dataset)?.name ?? "";

export class Slide {
    constructor(key, title, subtitle) {
        this.key = key;
        this.title = title;
        this.subtitle = subtitle;
    }

    panels() {
        return [];
    }
}

export class ChartSlide extends Slide {
    constructor(tab) {
        const family = families.get(tab.chart.family)?.title ?? tab.chart.family;
        super(
            `tab-${tab.key}`,
            tab.chart.title || named(tab.dataset).replace(/\.\w+$/, ""),
            `${family} · ${named(tab.dataset)}`,
        );
        this.tab = tab;
    }

    panels() {
        return [{ x: 0, y: 0, w: 1, h: 1, chart: this.tab.chart, dataset: this.tab.dataset }];
    }
}

export class BoardSlide extends Slide {
    constructor(tiles) {
        super("board", "Dashboard", `${tiles.length} panel${tiles.length === 1 ? "" : "s"}`);
        this.tiles = tiles;
    }

    panels() {
        const rows = Math.max(...this.tiles.map((tile) => tile.y + tile.h));
        return this.tiles.map((tile) => ({
            x: tile.x / COLUMNS,
            y: tile.y / rows,
            w: tile.w / COLUMNS,
            h: tile.h / rows,
            chart: tile.chart,
            dataset: tile.dataset,
            html: tile.pin?.html,
        }));
    }
}

export class SlideSource {
    constructor(id, slides) {
        this.id = id;
        this.slides = slides;
    }
}

export const sources = new Registry();

sources.register(
    new SlideSource("charts", () =>
        store.tabs
            .filter((tab) => tab.chart?.family && families.has(tab.chart.family))
            .map((tab) => new ChartSlide(tab)),
    ),
);
sources.register(new SlideSource("board", () => (store.board.length ? [new BoardSlide(store.board)] : [])));

export const deck = () => sources.all().flatMap((source) => source.slides());

export const paint = (panel, width, height) =>
    panel.html ? Promise.resolve(panel.html) : tileHtml(width, height, panel.chart, panel.dataset);
