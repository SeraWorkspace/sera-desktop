import { store } from "../core/store.js";

export const COLUMNS = 12;
const SIZE = { w: 6, h: 6 };

let issued = 0;

export class Tile {
    constructor({ dataset, chart, pin = null, x = 0, y = 0, w = SIZE.w, h = SIZE.h }) {
        this.key = ++issued;
        this.dataset = dataset;
        this.chart = structuredClone(chart);
        this.pin = pin;
        Object.assign(this, Tile.fit({ x, y, w, h }));
    }

    static fit({ x, y, w, h }) {
        const width = Math.min(COLUMNS, Math.max(2, Math.round(w)));
        return {
            x: Math.min(COLUMNS - width, Math.max(0, Math.round(x))),
            y: Math.max(0, Math.round(y)),
            w: width,
            h: Math.max(2, Math.round(h)),
        };
    }

    overlaps(other) {
        return (
            this.key !== other.key &&
            this.x < other.x + other.w &&
            other.x < this.x + this.w &&
            this.y < other.y + other.h &&
            other.y < this.y + this.h
        );
    }

    with(patch) {
        return Object.assign(Object.create(Tile.prototype), this, Tile.fit({ ...this, ...patch }));
    }

    saved() {
        const { dataset, chart, pin, x, y, w, h } = this;
        return { dataset, chart, x, y, w, h, ...(pin ? { pin } : {}) };
    }
}

class Board {
    publish(board) {
        store.set({ board });
    }

    spot() {
        for (let y = 0; ; y += 1) {
            for (let x = 0; x + SIZE.w <= COLUMNS; x += 1) {
                const probe = new Tile({ dataset: null, chart: null, x, y });
                if (!store.board.some((tile) => probe.overlaps(tile))) return { x, y };
            }
        }
    }

    pin(dataset = store.active, chart = store.chart) {
        if (dataset === null || !chart.family) return;
        this.publish([...store.board, new Tile({ dataset, chart, ...this.spot() })]);
    }

    keep(pin) {
        this.publish([...store.board, new Tile({ dataset: null, chart: null, pin, ...this.spot() })]);
    }

    place(key, patch) {
        const moved = store.board.find((tile) => tile.key === key)?.with(patch);
        if (!moved) return;
        const settled = [moved];
        store.board
            .filter((tile) => tile.key !== key)
            .sort((a, b) => a.y - b.y || a.x - b.x)
            .forEach((tile) => {
                let placed = tile;
                for (
                    let clash = settled.find((t) => placed.overlaps(t));
                    clash;
                    clash = settled.find((t) => placed.overlaps(t))
                ) {
                    placed = placed.with({ y: clash.y + clash.h });
                }
                settled.push(placed);
            });
        this.publish(store.board.map((tile) => settled.find((t) => t.key === tile.key)));
    }

    remove(key) {
        this.publish(store.board.filter((tile) => tile.key !== key));
    }

    prune() {
        const open = new Set(store.datasets.map((d) => d.id));
        const kept = (tile) => Boolean(tile.pin) || open.has(tile.dataset);
        store.board.every(kept) || this.publish(store.board.filter(kept));
    }

    saved() {
        return store.board.map((tile) => tile.saved());
    }

    restore(tiles = []) {
        this.publish(tiles.filter((tile) => tile.chart?.family || tile.pin?.html).map((tile) => new Tile(tile)));
    }

    start() {
        store.on("datasets", () => this.prune());
    }
}

export const board = new Board();
