import { Bus } from "../core/bus.js";
import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "../views/toast.js";
import { board } from "./board.js";
import { finder } from "./find.js";
import { notebooks } from "./notebooks.js";
import { recipes } from "./insight-code.js";

const KEY = "insights.dismissed";
const DELAY = 300;

export const plain = (text) => text.replaceAll("`", "");

const always = () => true;

const ranked = (a, b) => b.score - a.score || (a.key < b.key ? -1 : 1);

export class CardAction {
    constructor({ id, title, glyph, run, enabled = always }) {
        this.id = id;
        this.title = title;
        this.glyph = glyph;
        this.run = run;
        this.enabled = enabled;
    }
}

export const cardActions = new Registry();

export function chartOf(insight) {
    const spec = insight.chart;

    return {
        ...structuredClone(store.chart),
        family: spec.family,
        variant: spec.variant,
        bindings: { ...spec.bindings },
        aggregate: spec.aggregate,
        title: "",
        methods: [],
        ...(spec.grain ? { grain: spec.grain, empty: "zero" } : { grain: undefined }),
    };
}

class Insights extends Bus {
    detectors = [];
    found = [];
    waiting = new Set();
    timings = new Map();
    #ticket = 0;
    #key = "";
    #timer = 0;

    start() {
        const later = () => {
            clearTimeout(this.#timer);
            this.#timer = setTimeout(() => this.scan(), DELAY);
        };

        store.on("active", later);
        store.on("revision", later);
        preferences.on(KEY, () => this.emit("change"));
    }

    get dataset() {
        return store.datasets.find((d) => d.id === store.active) ?? null;
    }

    get place() {
        return this.dataset?.path ?? this.dataset?.name ?? "";
    }

    get dismissed() {
        return new Set(preferences.get(KEY, {})[this.place] ?? []);
    }

    get shown() {
        const hidden = this.dismissed;
        return this.found.filter((insight) => !hidden.has(insight.key));
    }

    get hidden() {
        const hidden = this.dismissed;
        return this.found.filter((insight) => hidden.has(insight.key));
    }

    get busy() {
        return this.waiting.size > 0;
    }

    async scan(force = false) {
        const id = store.active;
        const key = `${id}:${store.revision}`;

        if (id === null || (key === this.#key && !force)) return;

        this.#key = key;
        const ticket = ++this.#ticket;

        if (!this.detectors.length) this.detectors = await call("insights.detectors");

        this.found = [];
        this.timings.clear();
        this.waiting = new Set(this.detectors.map((d) => d.id));
        this.emit("change");

        await Promise.all(this.detectors.map((detector) => this.run(id, detector, ticket)));
    }

    async run(id, detector, ticket) {
        const current = () => ticket === this.#ticket;

        try {
            const result = await call("insights.run", { id, detector: detector.id });

            if (!current()) return;

            this.timings.set(detector.id, result.took);
            this.found = [...this.found, ...result.insights].sort(ranked);
        } catch (error) {
            if (current()) toasts.error(error);
        } finally {
            if (current()) {
                this.waiting.delete(detector.id);
                this.emit("change");
            }
        }
    }

    reload() {
        this.detectors = [];
        return store.active === null ? null : this.scan(true);
    }

    title(insight) {
        return this.detectors.find((d) => d.id === insight.detector)?.title ?? insight.detector;
    }

    dismiss(insight, hidden = true) {
        const all = preferences.get(KEY, {});
        const kept = new Set(all[this.place] ?? []);

        hidden ? kept.add(insight.key) : kept.delete(insight.key);
        preferences.set(KEY, { ...all, [this.place]: [...kept] });
    }

    restore() {
        const all = preferences.get(KEY, {});

        delete all[this.place];
        preferences.set(KEY, all);
    }

    rows(insight) {
        insight.rows.length && finder.show(insight.rows);
    }

    open(insight) {
        store.set({ chart: chartOf(insight), mode: "chart" });
    }

    pin(insight, html) {
        const title = plain(insight.statement);

        if (insight.chart && !insight.figure) {
            return board.pin(store.active, { ...chartOf(insight), title });
        }

        board.keep({ id: insight.key, title, html });
        toasts.show("Pinned to the dashboard");
    }

    async notebook(insight) {
        const found = await call("code.processes", { id: store.active, dialect: "pandas" });
        const choices = [insight.detector, insight.chart?.family, "figure"];
        const recipe = choices.map((id) => recipes.get(id)).find(Boolean);

        const code = [
            found.code.replace(/\nprint\(df\)\s*$/, "").trim(),
            "import seraplot as sp",
            "",
            `print(${JSON.stringify(plain(insight.statement))})`,
            ...recipe.lines(insight),
        ];

        await notebooks.insert(code.join("\n"));
    }
}

export const insights = new Insights();

const ACTIONS = [
    {
        id: "open",
        title: "Open as chart",
        glyph: "chart",
        run: (insight) => insights.open(insight),
        enabled: (insight) => Boolean(insight.chart),
    },
    {
        id: "pin",
        title: "Pin to the dashboard",
        glyph: "plus",
        run: (insight, html) => insights.pin(insight, html),
    },
    {
        id: "notebook",
        title: "Send to the notebook",
        glyph: "code",
        run: (insight) => insights.notebook(insight),
    },
    {
        id: "rows",
        title: "Show the rows",
        glyph: "table",
        run: (insight) => insights.rows(insight),
        enabled: (insight) => insight.rows.length > 0,
    },
    {
        id: "dismiss",
        title: "Dismiss",
        glyph: "eye-off",
        run: (insight) => insights.dismiss(insight),
        enabled: (_, hidden) => !hidden,
    },
    {
        id: "restore",
        title: "Show again",
        glyph: "check",
        run: (insight) => insights.dismiss(insight, false),
        enabled: (_, hidden) => hidden,
    },
];

ACTIONS.forEach((action) => cardActions.register(new CardAction(action)));
