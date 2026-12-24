import { h } from "../core/dom.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { families } from "../engine/families.js";
import { tabs } from "../commands/tabs.js";

const count = (n, one) => `${Number(n ?? 0).toLocaleString("en-US")} ${one}${n === 1 ? "" : "s"}`;

export class Kind {
    constructor(id, glyph, label) {
        this.id = id;
        this.glyph = glyph;
        this.label = label;
    }

    get drawn() {
        return false;
    }

    title(card) {
        return card.title ?? this.label;
    }

    facts() {
        return [];
    }

    body(card) {
        return h(
            "ul.canvas-facts",
            {},
            this.facts(card).map((fact) => h("li", {}, fact)),
        );
    }

    async open(card, actions) {
        card.dataset === undefined || (await actions.activate(card.dataset));
    }
}

export class DatasetKind extends Kind {
    facts(card) {
        const live = store.datasets.find((d) => d.id === card.dataset);
        return [count(live?.rows ?? card.rows, "row"), count(live?.columns ?? card.columns, "column")];
    }

    async open(card, actions) {
        await super.open(card, actions);
        store.set({ mode: "table" });
    }
}

export class StepKind extends Kind {
    constructor(id, glyph, label, panel) {
        super(id, glyph, label);
        this.panel = panel;
    }

    facts(card) {
        return [card.enabled === false ? "Turned off" : this.label];
    }

    async open(card, actions) {
        await super.open(card, actions);
        store.set({ mode: "table" });
        actions.reveal(this.panel);
    }
}

export class CellKind extends Kind {
    facts(card) {
        return [card.notebook ?? "", "Notebook variable"].filter(Boolean);
    }

    async open() {
        store.notebook && store.set({ mode: "notebook" });
    }
}

export class ChartKind extends Kind {
    get drawn() {
        return true;
    }

    title(card) {
        const family = families.get(card.chart?.family)?.title ?? card.chart?.family ?? "Chart";
        return card.chart?.title || family;
    }

    async open(card, actions) {
        card.tab ? await tabs.select(card.tab) : await super.open(card, actions);
        store.set({ mode: "chart" });
    }
}

export class NoteKind extends Kind {
    title() {
        return this.label;
    }

    body(card, { write }) {
        return h("textarea.canvas-note", {
            value: card.text ?? "",
            placeholder: "Write a note",
            "aria-label": "Note",
            spellcheck: "true",
            oninput: (e) => write(card.id, e.target.value),
            onpointerdown: (e) => e.stopPropagation(),
            onwheel: (e) => e.stopPropagation(),
        });
    }

    async open() {}
}

export const kinds = new Registry();

kinds.register(new CellKind("cell", "code", "Notebook cell"));
kinds.register(new DatasetKind("dataset", "table", "Dataset"));
kinds.register(new StepKind("step", "code", "Script step", "scripts"));
kinds.register(new StepKind("process", "filter", "Process", "processes"));
kinds.register(new ChartKind("chart", "chart", "Chart"));
kinds.register(new NoteKind("note", "note", "Note"));
