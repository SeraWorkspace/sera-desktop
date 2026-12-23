import { store } from "../core/store.js";
import { board, Tile } from "../commands/board.js";
import { notebooks } from "../commands/notebooks.js";
import { Slide, SlideSource, sources } from "../commands/present.js";
import { toasts } from "../views/toast.js";
import { theme } from "./outputs.js";

const text = (value) => [value ?? ""].flat().join("");
const escape = (value) => value.replace(/[&<>]/g, (c) => `&${{ "&": "amp", "<": "lt", ">": "gt" }[c]};`);
const image = (kind) => (value) =>
    `<img alt="" style="max-width:100%;max-height:100%" src="data:${kind};base64,${text(value).trim()}">`;

const MIMES = [
    ["text/html", text],
    ["image/svg+xml", text],
    ["image/png", image("image/png")],
    ["image/jpeg", image("image/jpeg")],
    ["text/plain", (value) => `<pre>${escape(text(value))}</pre>`],
];

const FIT = [
    "body{padding:8px;overflow:auto;box-sizing:border-box}",
    "svg{max-width:100%;height:auto}",
    "table{border:0;width:100%}",
    "th,td{border-top:0;border-left:0;border-right:0}",
].join("");
const CODE = /^(?:#|import\s|from\s+\S+\s+import\s)/;

const STREAM = (output) => `<pre>${escape(text(output.text))}</pre>`;

export function snapshot(outputs = []) {
    const parts = outputs.flatMap((output) => {
        if (output.output_type === "stream") return [STREAM(output)];
        const data = output.data ?? {};
        const found = MIMES.find(([mime]) => data[mime] !== undefined);
        return found ? [found[1](data[found[0]])] : [];
    });
    return parts.length ? `<style>${theme()}${FIT}</style>${parts.join("")}` : "";
}

const mint = () => `pin-${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
const firstLine = (cell) =>
    notebooks
        .source(cell)
        .split("\n")
        .find((line) => line.trim() && !CODE.test(line.trim()))
        ?.trim()
        .slice(0, 48) ?? "Cell output";

export class PinSlide extends Slide {
    constructor(tile) {
        super(`pin-${tile.pin.id}`, tile.pin.title, `${tile.pin.notebook.split(/[\\/]/).pop()} · cell output`);
        this.tile = tile;
    }

    panels() {
        return [{ x: 0, y: 0, w: 1, h: 1, html: this.tile.pin.html }];
    }
}

class Pins {
    constructor() {
        notebooks.pins = this;
        sources.register(
            new SlideSource("pins", () =>
                store.board.filter((tile) => tile.pin?.notebook).map((tile) => new PinSlide(tile)),
            ),
        );
    }

    tiles(id) {
        return store.board.filter((tile) => tile.pin?.id === id);
    }

    pinned(cell) {
        const id = cell?.metadata?.sera?.pin;
        return Boolean(id) && this.tiles(id).length > 0;
    }

    pin(index) {
        const cell = notebooks.cells[index];
        const html = snapshot(cell?.outputs);
        if (!html) return toasts.show("Run the cell first: it has no output to pin");
        const id = cell.metadata?.sera?.pin ?? mint();
        if (this.tiles(id).length) return toasts.show("This output is already on the dashboard");
        const cells = [...notebooks.cells];
        cells[index] = { ...cell, metadata: { ...cell.metadata, sera: { ...cell.metadata?.sera, pin: id } } };
        notebooks.publish(cells);
        const pin = { id, notebook: store.notebook.path, title: firstLine(cell), html };
        board.publish([...store.board, new Tile({ dataset: null, chart: null, pin, ...board.spot() })]);
        toasts.show("Pinned to the dashboard and the presentation; it follows each run of the cell");
    }

    unpin(index) {
        const id = notebooks.cells[index]?.metadata?.sera?.pin;
        board.publish(store.board.filter((tile) => tile.pin?.id !== id));
    }

    ran(index) {
        const cell = notebooks.cells[index];
        const id = cell?.metadata?.sera?.pin;
        if (!id || !this.tiles(id).length || cell.metadata.sera.ok === false) return;
        const html = snapshot(cell.outputs);
        html &&
            board.publish(
                store.board.map((tile) =>
                    tile.pin?.id === id
                        ? Object.assign(Object.create(Tile.prototype), tile, { pin: { ...tile.pin, html } })
                        : tile,
                ),
            );
    }
}

export const pins = new Pins();
