import { h, icon } from "../core/dom.js";
import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { notebooks } from "../commands/notebooks.js";
import { languages } from "../engine/code.js";
import { families, recipe } from "../engine/families.js";
import { preferences } from "../layout/preferences.js";
import { menu, MenuEntry } from "../views/menu.js";
import { toasts } from "../views/toast.js";

const DIALECTS = new Map([
    ["pandas", "pandas"],
    ["polars", "Polars"],
]);
const LIBRARIES = new Map([...DIALECTS, ["seraplot", "SeraPlot"]]);
const SIZE = { width: 960, height: 600 };

const plural = (count, word) => `${count} ${word}${count === 1 ? "" : "s"}`;
const lines = (text) => text.split(/(?<=\n)/);
const joined = (cell) => [cell.source ?? []].flat().join("");

export const origin = (cell) => cell?.metadata?.sera?.generated ?? null;

export function variableFor(name) {
    const stem = String(name ?? "df")
        .replace(/\.[^.]+$/, "")
        .toLowerCase()
        .replace(/[^\p{L}\p{N}_]+/gu, "_")
        .replace(/^_+|_+$/g, "");
    return /^\p{L}|^_/u.test(stem) ? stem : `df_${stem || "data"}`;
}

const LABELS = new Map([
    ["read", (piece) => piece.title],
    ["script", (piece) => `${piece.title} · ${plural(piece.steps, "step")}`],
    ["processes", (piece) => `${piece.title} · ${plural(piece.steps, "step")}`],
    ["all", (piece) => piece.title],
    ["chart", (piece) => piece.title],
]);

class Generator {
    get dialect() {
        const wanted = preferences.get("dialect", "pandas");
        return DIALECTS.has(wanted) ? wanted : "pandas";
    }

    datasetFor(generated) {
        return store.datasets.find(
            (dataset) => dataset.path === generated.path && (dataset.section ?? null) === (generated.section ?? null),
        );
    }

    variable(dataset) {
        const earlier = notebooks.cells.map(origin).find((generated) => generated?.path === dataset.path);
        return earlier?.variable ?? variableFor(dataset.name);
    }

    async pieces(dataset, dialect, variable) {
        return call("code.cells", { id: dataset.id, dialect, variable });
    }

    async chart(dataset, variable) {
        const chart = store.chart;
        if (!chart?.family || store.active !== dataset.id) return null;
        const stage = document.querySelector(".chart-stage");
        const size = stage?.clientWidth ? { width: stage.clientWidth, height: stage.clientHeight } : SIZE;
        const drawn = await recipe(size.width, size.height, chart, dataset.id, { exporting: true });
        const title = families.get(chart.family)?.title ?? chart.family;
        return {
            found: { dialect: "seraplot", variable },
            piece: { part: "chart", title: `The ${title} chart`, code: languages.get("python").cell(drawn) },
        };
    }

    async piece(dataset, generated) {
        if (generated.part === "chart") return (await this.chart(dataset, generated.variable))?.piece;
        const found = await this.pieces(dataset, generated.dialect, generated.variable);
        return found.cells.find((p) => p.part === generated.part && p.script === generated.script);
    }

    async open(anchor) {
        const dataset = store.dataset;
        const chart = Boolean(store.chart?.family);
        if (!dataset) {
            toasts.show("Open a dataset first: its steps become cells here");
            return;
        }
        const found = await this.pieces(dataset, this.dialect, this.variable(dataset));
        const entries = found.cells.map((piece) => {
            const missed = piece.missed ? ` · ${plural(piece.missed, "line")} as comments` : "";
            return new MenuEntry(
                `${LABELS.get(piece.part)(piece)}${missed}`,
                () => this.place(dataset, found, piece),
                piece.part === "read" || piece.steps > 0,
            );
        });
        chart &&
            entries.push(
                new MenuEntry("The chart as SeraPlot code", () =>
                    this.chart(dataset, found.variable)
                        .then((made) => made && this.place(dataset, made.found, made.piece))
                        .catch((error) => toasts.error(error)),
                ),
            );
        menu.below(anchor, entries);
    }

    place(dataset, found, piece) {
        const generated = {
            part: piece.part,
            script: piece.script,
            path: dataset.path,
            section: dataset.section ?? null,
            name: dataset.name,
            dialect: found.dialect,
            variable: found.variable,
            code: piece.code,
        };
        const cells = [...notebooks.cells];
        const at = Math.min(store.cell + 1, cells.length);
        const blank = cells[store.cell] && !joined(cells[store.cell]).trim() && !origin(cells[store.cell]);
        const cell = {
            cell_type: "code",
            execution_count: null,
            metadata: { sera: { generated } },
            outputs: [],
            source: lines(piece.code),
        };
        const index = blank ? store.cell : at;
        cells.splice(index, blank ? 1 : 0, cell);
        notebooks.publish(cells, { cell: index, picked: [], focus: index, mode: "notebook" });
        toasts.show(`${piece.title} is cell ${index + 1}`);
    }

    edited(cell) {
        const generated = origin(cell);
        return Boolean(generated) && joined(cell) !== generated.code;
    }

    async regenerate(index) {
        const cell = notebooks.cells[index];
        const generated = origin(cell);
        const dataset = generated && this.datasetFor(generated);
        if (!dataset) {
            toasts.show(`Open ${generated?.name ?? "its dataset"} to regenerate this cell`);
            return;
        }
        const piece = await this.piece(dataset, generated);
        if (!piece) {
            toasts.show(
                generated.part === "chart"
                    ? `Show the chart of ${dataset.name} to regenerate this cell`
                    : `${generated.script ?? generated.part} is no longer in ${dataset.name}`,
            );
            return;
        }
        const cells = [...notebooks.cells];
        const sera = { ...cell.metadata.sera, generated: { ...generated, code: piece.code } };
        cells[index] = { ...cell, metadata: { ...cell.metadata, sera }, source: lines(piece.code) };
        notebooks.publish(cells);
        toasts.show(
            piece.code === generated.code && !this.edited(cell)
                ? "Already up to date with the app"
                : `Cell ${index + 1} follows ${dataset.name} again`,
        );
    }

    banner(cell, index) {
        const generated = origin(cell);
        if (!generated) return null;
        const edited = this.edited(cell);
        const what = generated.script ? `script ${generated.script}` : LABELS_SHORT.get(generated.part);
        return h(
            "div.cell-origin",
            { onclick: (event) => event.stopPropagation() },
            icon("code"),
            h("span.origin-what", {}, `From ${generated.name} · ${what}`),
            h("span.origin-detail", {}, `${LIBRARIES.get(generated.dialect)} on ${generated.variable}`),
            edited && h("span.origin-edited", { title: "You changed this cell since it was generated" }, "edited"),
            !notebooks.readonly &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        title: edited
                            ? "Write the cell again from the app, replacing your edits"
                            : "Write the cell again from the app's current steps",
                        onclick: () => this.regenerate(index).catch((error) => toasts.error(error)),
                    },
                    icon("reset"),
                    "Regenerate",
                ),
        );
    }
}

const LABELS_SHORT = new Map([
    ["read", "read"],
    ["processes", "filters and processes"],
    ["all", "every step"],
    ["chart", "chart"],
]);

export const generator = new Generator();
