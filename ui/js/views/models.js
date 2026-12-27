import { h, icon } from "../core/dom.js";
import { count, fixed, plural } from "../core/format.js";
import { translator } from "../core/i18n.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { models } from "../commands/models.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { token } from "../engine/frames.js";
import { View } from "./view.js";

const FRAME_STYLE = [
    "<style>",
    "html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}",
    "[role=main],[role=main]>div{border-radius:0!important;box-shadow:none!important}",
    "[role=main],[role=main] *{overflow:visible!important}",
    "</style>",
].join("");

const QUIET = [{ name: "no_title", args: {}, enabled: true }];

const TASKS = [
    ["auto", "Guess from the target"],
    ["regression", "Regression"],
    ["classification", "Classification"],
];

const SPLITS = {
    time: (lab) => `Expanding windows ordered by ${lab.order}`,
    shuffled: (lab) => `Shuffled ${lab.folds}-fold, seed ${lab.seed}`,
};

const PICK = "Pick the column to predict, then train.";

const LABEL_GUTTER = 34;

const word = (text) => translator.text(text);

const taskTitle = (id) => TASKS.find(([known]) => known === id)?.[1] ?? id;

const score = (value) => fixed(value, Math.abs(value) >= 100 ? 1 : 3);

class Panel {
    constructor({ id, title, family, gutter = 0, shown = () => true }) {
        this.id = id;
        this.title = title;
        this.family = family;
        this.gutter = gutter;
        this.shown = shown;
    }

    caption() {
        return "";
    }
}

class Leaderboard extends Panel {
    caption(lab) {
        return lab.leaderboard[0].scores[0].title;
    }

    kwargs(lab) {
        const ranked = [...lab.leaderboard].reverse();

        return {
            labels: ranked.map((entry) => word(entry.title)),
            values: ranked.map((entry) => entry.scores[0].mean),
        };
    }
}

class Importance extends Panel {
    caption(lab) {
        return `Drop in ${lab.leaderboard[0].scores[0].title} when a column is shuffled`;
    }

    kwargs(lab) {
        const ranked = [...lab.importance].reverse();

        return {
            labels: ranked.map((found) => found.input),
            values: ranked.map((found) => Math.max(found.drop, 0)),
        };
    }
}

class Residuals extends Panel {
    caption() {
        return "Actual value by height, out-of-fold prediction across";
    }

    kwargs(lab) {
        return {
            x: lab.residuals.predicted,
            y: lab.residuals.actual,
            color_hex: token("--chart-focus"),
        };
    }
}

class Confusion extends Panel {
    caption() {
        return "Actual class by row, predicted class by column";
    }

    kwargs(lab) {
        return {
            labels: lab.classes,
            col_labels: lab.classes,
            values: lab.residuals.confusion.flat(),
            variant: "annotated",
        };
    }
}

class Dependence extends Panel {
    constructor(nth) {
        super({
            id: `dependence-${nth}`,
            title: "Partial dependence",
            family: "line",
            shown: (lab) => lab.dependence.length > nth,
        });

        this.nth = nth;
    }

    curve(lab) {
        return lab.dependence[this.nth];
    }

    caption(lab) {
        const curve = this.curve(lab);
        const target = curve.class ? `chance of ${curve.class}` : lab.target;

        return `Average ${target} as ${curve.input} changes`;
    }

    kwargs(lab) {
        const curve = this.curve(lab);

        return {
            labels: curve.grid.map((value) => score(value)),
            values: curve.average,
        };
    }
}

const regression = (lab) => lab.task === "regression";

const classification = (lab) => lab.task === "classification";

export const panels = new Registry();

panels.register(
    new Leaderboard({
        id: "leaderboard",
        title: "Leaderboard",
        family: "hbar",
        gutter: LABEL_GUTTER,
    }),
);

panels.register(
    new Importance({
        id: "importance",
        title: "Feature importance",
        family: "hbar",
        gutter: LABEL_GUTTER,
    }),
);

panels.register(
    new Residuals({
        id: "residuals",
        title: "Residuals",
        family: "scatter",
        shown: regression,
    }),
);

panels.register(
    new Confusion({
        id: "confusion",
        title: "Confusion",
        family: "heatmap",
        shown: classification,
    }),
);

[0, 1, 2].forEach((nth) => panels.register(new Dependence(nth)));

class Figure {
    #painted = "";

    constructor(panel, lab) {
        this.panel = panel;
        this.lab = lab;

        this.frame = h("iframe.model-frame", {
            title: panel.title,
            sandbox: "allow-scripts",
        });

        const head = h("header", {}, h("h3", {}, panel.title), h("small", {}, panel.caption(lab)));

        this.element = h(
            "article.model-card",
            { dataset: { panel: panel.id } },
            head,
            h("div.model-chart", {}, this.frame),
        );
    }

    styled(page) {
        const look = wardrobe.ambience(store.brand?.values ?? {}, false, "2d");
        const calls = [...look, ...QUIET];

        return calls.reduce((html, call) => engine.apply(html, call.name, call.args), page);
    }

    async render() {
        const { width, height } = this.frame.getBoundingClientRect();

        if (!width || !height || store.engine !== "ready") return;

        const size = {
            width: Math.round(width - this.panel.gutter),
            height: Math.round(height),
        };

        const signature = JSON.stringify([size, store.brand, translator.locale.id]);

        if (signature === this.#painted) return;

        this.#painted = signature;

        try {
            const kwargs = { ...this.panel.kwargs(this.lab), ...size };
            const page = await engine.render(this.panel.family, kwargs);

            this.frame.srcdoc = FRAME_STYLE + this.styled(page);
            this.element.dataset.drawn = "";
        } catch (error) {
            const message = String(error?.message ?? error);

            this.frame.replaceWith(h("p.model-failed", {}, message));
        }
    }
}

class Form {
    field(label, control) {
        return h("label.model-field", {}, h("span", {}, label), control);
    }

    select(value, options, change) {
        const option = ([id, label]) => {
            return h("option", { value: id, selected: id === value }, label);
        };

        const attributes = {
            onchange: (event) => change(event.target.value),
        };

        return h("select", attributes, options.map(option));
    }

    number(value, change, { min, max }) {
        const attributes = {
            type: "number",
            value: String(value),
            min: String(min),
            max: String(max),
            onchange: (event) => change(Number(event.target.value)),
        };

        return h("input", attributes);
    }

    target() {
        const named = store.schema.map((column) => [column.name, column.name]);
        const columns = [["", "Choose a column…"], ...named];
        const change = (target) => models.set({ target });

        const control = this.select(models.choice.target, columns, change);

        control.classList.add("model-target");

        return this.field("Target", control);
    }

    task() {
        const change = (task) => models.set({ task });

        return this.field("Task", this.select(models.choice.task, TASKS, change));
    }

    seed() {
        const change = (seed) => models.set({ seed });
        const range = { min: 0, max: 2 ** 31 };

        return this.field("Seed", this.number(models.choice.seed, change, range));
    }

    folds() {
        const change = (folds) => models.set({ folds });
        const range = { min: 2, max: 10 };

        return this.field("Folds", this.number(models.choice.folds, change, range));
    }

    learner(learner) {
        const attributes = {
            type: "button",
            role: "switch",
            "aria-checked": String(models.choice.picked.has(learner.id)),
            dataset: { learner: learner.id },
            onclick: () => models.toggle(learner.id),
        };

        return h("button.model-learner", attributes, learner.title);
    }

    cancel(running) {
        const done = running.total ? ` ${running.done}/${running.total}` : "";

        const attributes = {
            type: "button",
            onclick: () => models.cancel(),
        };

        const label = h("span", {}, `Cancel${done}`);

        return h("button.tool.model-cancel", attributes, icon("stop"), label);
    }

    run() {
        if (models.running) return this.cancel(models.running);

        const attributes = {
            type: "button",
            disabled: !models.choice.target || !models.choice.picked.size,
            onclick: () => models.train(),
        };

        return h("button.primary.model-train", attributes, icon("play"), h("span", {}, "Train"));
    }

    element() {
        const fields = h("div.model-fields", {}, this.target(), this.task(), this.seed(), this.folds());

        const learners = h(
            "div.model-learners",
            { role: "group", "aria-label": "Models to train" },
            models.learners.map((learner) => this.learner(learner)),
        );

        return h("form.model-form", { onsubmit: (event) => event.preventDefault() }, fields, learners, this.run());
    }
}

class Summary {
    constructor(lab) {
        this.lab = lab;
    }

    rows() {
        const { lab } = this;

        if (!lab.sampled) return `${count(lab.rows)} rows`;

        return `${count(lab.rows)} of ${count(lab.total)} rows`;
    }

    facts() {
        const { lab } = this;

        return [
            ["Task", taskTitle(lab.task)],
            ["Rows", this.rows()],
            ["Split", SPLITS[lab.split](lab)],
            ["Inputs", lab.inputs.map((input) => input.name).join(", ")],
        ];
    }

    excluded() {
        const { excluded } = this.lab;

        if (!excluded.length) return null;

        const item = (left) => {
            return h("li", {}, h("code", { translate: "no" }, left.column), ` ${left.reason}`);
        };

        return h(
            "details.model-excluded",
            {},
            h("summary", {}, `${plural(excluded.length, "column")} left out to avoid leakage`),
            h("ul", {}, excluded.map(item)),
        );
    }

    actions(entry) {
        const python = {
            type: "button",
            title: "Send this pipeline to the notebook as Python",
            "aria-label": "Send this pipeline to the notebook as Python",
            onclick: () => models.notebook(entry.learner),
        };

        const copy = {
            type: "button",
            title: "Copy this pipeline as Python",
            "aria-label": "Copy this pipeline as Python",
            onclick: () => models.copy(entry.learner),
        };

        return h(
            "td.model-actions",
            {},
            h("button.tool.model-python", python, icon("code")),
            h("button.tool.model-copy", copy, icon("copy")),
        );
    }

    row(entry) {
        const best = entry.learner === this.lab.best;

        const cells = entry.scores.map((found) => {
            return h("td.num", {}, `${score(found.mean)} ± ${score(found.spread)}`);
        });

        const attributes = {
            className: best ? "best" : "",
            dataset: { learner: entry.learner },
        };

        return h(
            "tr",
            attributes,
            h("th", { scope: "row" }, entry.title),
            cells,
            h("td.num", {}, `${count(Math.round(entry.took))} ms`),
            this.actions(entry),
        );
    }

    head() {
        const { leaderboard } = this.lab;

        const titles = leaderboard[0].scores.map((found) => {
            return h("th.num", { scope: "col" }, found.title);
        });

        return h(
            "tr",
            {},
            h("th", { scope: "col" }, "Model"),
            titles,
            h("th.num", { scope: "col" }, "Time"),
            h("th", { scope: "col" }),
        );
    }

    table() {
        const { leaderboard } = this.lab;

        return h(
            "table.model-board",
            {},
            h("thead", {}, this.head()),
            h(
                "tbody",
                {},
                leaderboard.map((entry) => this.row(entry)),
            ),
        );
    }

    element() {
        const term = ([name, value]) => [h("dt", {}, name), h("dd", {}, value)];
        const facts = h("dl", {}, this.facts().flatMap(term));

        const board = h("div.model-board-scroll", {}, this.table());

        return h("section.model-summary", {}, facts, this.excluded(), board);
    }
}

export class ModelsView extends View {
    #figures = [];
    #lab = null;

    constructor(root) {
        super(root, ["active", "engine", "brand", "schema"]);

        models.on("change", () => this.root.hidden || this.render());

        const resized = new ResizeObserver(() => this.root.hidden || this.repaint());

        resized.observe(this.root);
    }

    repaint() {
        this.#figures.forEach((figure) => figure.render());
    }

    figures(lab) {
        if (lab !== this.#lab) {
            this.#lab = lab;

            this.#figures = panels
                .all()
                .filter((panel) => panel.shown(lab))
                .map((panel) => new Figure(panel, lab));
        }

        return this.#figures.map((figure) => figure.element);
    }

    status() {
        const { lab, running } = models;

        if (running) return `Training ${running.done} of ${running.total || "…"} steps`;

        if (!lab) return PICK;

        const best = lab.leaderboard[0];
        const metric = best.scores[0];

        return `${best.title} leads with ${metric.title} ${score(metric.mean)}`;
    }

    header() {
        return h(
            "header.models-bar",
            {},
            h("h2", {}, "Model lab"),
            h("span.models-status", { role: "status" }, this.status()),
        );
    }

    render() {
        if (store.active === null) return;

        models.load();

        const { lab, error } = models;

        this.fill(
            this.header(),
            new Form().element(),
            error && h("p.model-error", { role: "alert" }, error),
            lab && new Summary(lab).element(),
            lab && h("div.models-grid", {}, this.figures(lab)),
        );

        requestAnimationFrame(() => this.repaint());
    }
}
