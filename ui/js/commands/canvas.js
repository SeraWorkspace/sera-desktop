import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const NOTE = "note";
const SETTLE = 250;
const KEPT = ["id", "kind", "dataset", "x", "y", "w", "h", "text"];

const chartTabs = () =>
    store.tabs
        .map((tab) => ({ tab, chart: tab.key === store.tab && store.mode === "chart" ? store.chart : tab.chart }))
        .filter(({ chart }) => chart?.family);

class Space {
    #placed = new Map();
    #notes = new Map();
    #view = { x: 40, y: 40, k: 1 };
    #timer = 0;
    #ticket = 0;

    get view() {
        return this.#view;
    }

    publish(cards, links) {
        store.set({ canvas: { cards, links, view: this.#view } });
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.refresh(), SETTLE);
    }

    charts(tails) {
        const seen = new Map();
        return chartTabs().map(({ tab, chart }) => {
            const n = seen.get(tab.dataset) ?? 0;
            seen.set(tab.dataset, n + 1);
            const id = `chart:${tab.dataset}:${n}`;
            return { card: { id, kind: "chart", dataset: tab.dataset, tab: tab.key, chart }, from: tails[tab.dataset] };
        });
    }

    async refresh() {
        const ticket = ++this.#ticket;
        const found = store.datasets.length ? await call("canvas.lineage") : { cards: [], links: [], tails: {} };
        const charts = this.charts(found.tails ?? {});
        const links = [...found.links, ...charts.filter(({ from }) => from).map(({ card, from }) => [from, card.id])];
        const cards = [...found.cards, ...charts.map(({ card }) => card), ...this.#notes.values()].map((card) => ({
            ...card,
            ...this.#placed.get(card.id),
        }));
        const placed = cards.every((card) => Number.isFinite(card.x) && Number.isFinite(card.y))
            ? cards
            : await call("canvas.arrange", {
                  cards: cards.map(({ chart, ...rest }) => rest),
                  links,
              }).then((arranged) => arranged.map((card, at) => ({ ...cards[at], ...card })));
        if (ticket !== this.#ticket) return;
        placed.forEach((card) => this.#placed.set(card.id, { x: card.x, y: card.y }));
        this.publish(placed, links);
    }

    update(id, patch) {
        this.#placed.set(id, { ...this.#placed.get(id), ...patch });
        this.#notes.has(id) && this.#notes.set(id, { ...this.#notes.get(id), ...patch });
        const cards = store.canvas.cards.map((card) => (card.id === id ? { ...card, ...patch } : card));
        this.publish(cards, store.canvas.links);
    }

    move(id, x, y) {
        this.update(id, { x: Math.round(x), y: Math.round(y) });
    }

    look(view) {
        this.#view = { ...view };
        store.set({ canvas: { ...store.canvas, view: this.#view } });
    }

    note(x, y, text = "") {
        const id = `${NOTE}:${Date.now().toString(36)}${Math.random().toString(36).slice(2, 6)}`;
        const card = { id, kind: NOTE, text, x: Math.round(x), y: Math.round(y) };
        this.#notes.set(id, card);
        this.#placed.set(id, { x: card.x, y: card.y });
        this.publish([...store.canvas.cards, card], store.canvas.links);
        return card;
    }

    write(id, text) {
        const note = this.#notes.get(id);
        note && this.#notes.set(id, { ...note, text });
        this.publish(
            store.canvas.cards.map((card) => (card.id === id ? { ...card, text } : card)),
            store.canvas.links,
        );
    }

    remove(id) {
        this.#notes.delete(id);
        this.#placed.delete(id);
        this.publish(
            store.canvas.cards.filter((card) => card.id !== id),
            store.canvas.links,
        );
    }

    arrange() {
        [...this.#placed.keys()].filter((id) => !this.#notes.has(id)).forEach((id) => this.#placed.delete(id));
        return this.refresh();
    }

    saved() {
        const cards = (store.canvas?.cards ?? []).map((card) =>
            Object.fromEntries(KEPT.filter((key) => card[key] !== undefined).map((key) => [key, card[key]])),
        );
        return { cards, view: this.#view };
    }

    restore(saved) {
        this.#placed.clear();
        this.#notes.clear();
        (saved?.cards ?? []).forEach((card) => {
            Number.isFinite(card.x) && this.#placed.set(card.id, { x: card.x, y: card.y });
            card.kind === NOTE && this.#notes.set(card.id, card);
        });
        this.#view = saved?.view ?? { x: 40, y: 40, k: 1 };
        return this.refresh();
    }

    start() {
        ["datasets", "tabs", "revision"].forEach((topic) => store.on(topic, () => this.schedule()));
        store.on("chart", () => store.mode === "chart" && this.schedule());
        this.schedule();
    }
}

export const space = new Space();
