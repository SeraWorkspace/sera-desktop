import { h, icon } from "../core/dom.js";
import { count, fixed } from "../core/format.js";
import { store } from "../core/store.js";
import { cardActions, chartOf, insights, plain } from "../commands/insights.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { draw } from "../engine/families.js";
import { View } from "./view.js";

const FRAME_STYLE = [
    "<style>",
    "html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}",
    "</style>",
].join("");

const QUIET = [{ name: "no_title", args: {}, enabled: true }];

const STRENGTH = "Strength of the finding, from 0 to 1";
const LOOKING = "Looking for notable facts…";
const NOTHING = "Nothing stands out in this data yet.";

function statement(text) {
    const coded = (part) => h("code", { translate: "no" }, part);

    return text.split("`").map((part, index) => (index % 2 ? coded(part) : part));
}

function figure(value) {
    if (Math.abs(value) >= 1000) return count(Math.round(value));

    if (Number.isInteger(value)) return String(value);

    return fixed(value, Math.abs(value) >= 1 ? 2 : 3);
}

class Picture {
    constructor(insight) {
        this.insight = insight;
    }

    styled(page) {
        const calls = [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET];

        return calls.reduce((html, call) => engine.apply(html, call.name, call.args), page);
    }
}

class ChartPicture extends Picture {
    async html(width, height) {
        const chart = { ...chartOf(this.insight), title: " ", methods: QUIET };
        const page = await draw(width, height, chart, store.active);

        return engine.apply(page, "no_title", {});
    }
}

class FigurePicture extends Picture {
    async html(width, height) {
        const { figure: drawn, columns } = this.insight;
        const labels = drawn.labels.length ? drawn.labels : drawn.values.map(() => columns[0]);

        const kwargs = {
            labels,
            values: drawn.values,
            width,
            height,
        };

        return this.styled(await engine.render(drawn.family, kwargs));
    }
}

const PICTURES = { chart: ChartPicture, figure: FigurePicture };

const picture = (insight) => new PICTURES[insight.figure ? "figure" : "chart"](insight);

class Card {
    #html = "";
    #painted = "";

    constructor(insight, title, hidden) {
        this.insight = insight;
        this.hidden = hidden;
        this.picture = picture(insight);

        this.frame = h("iframe.insight-frame", {
            title: plain(insight.statement),
            sandbox: "allow-scripts",
        });

        this.element = h(
            "article.insight",
            { dataset: { detector: insight.detector, key: insight.key } },
            this.head(title),
            h("p.insight-statement", {}, statement(insight.statement)),
            h("div.insight-chart", {}, this.frame),
            this.proof(),
            h("footer.insight-actions", {}, this.actions()),
        );
    }

    head(title) {
        const score = fixed(this.insight.score, 2);

        return h(
            "header.insight-head",
            {},
            h("span.insight-kind", {}, title),
            h("span.insight-score", { title: STRENGTH }, score),
        );
    }

    proof() {
        const { insight } = this;
        const cited = insight.columns.length ? ` · ${insight.columns.join(", ")}` : "";
        const rows = `${count(insight.cited)} rows${cited}`;
        const term = (n) => [h("dt", {}, n.name), h("dd", {}, figure(n.value))];
        const numbers = insight.numbers.flatMap(term);

        return h(
            "details.insight-proof",
            {},
            h("summary", {}, h("span", {}, insight.test), h("small", {}, rows)),
            h("dl", {}, numbers),
        );
    }

    button(action) {
        const label = action.id === "open" ? h("span", {}, "Open") : null;

        const attributes = {
            type: "button",
            title: action.title,
            "aria-label": action.title,
            onclick: () => action.run(this.insight, this.#html),
        };

        return h(`button.tool.insight-${action.id}`, attributes, icon(action.glyph), label);
    }

    actions() {
        return cardActions
            .all()
            .filter((action) => action.enabled(this.insight, this.hidden))
            .map((action) => this.button(action));
    }

    async render() {
        const { width, height } = this.frame.getBoundingClientRect();

        if (!width || !height || store.engine !== "ready") return;

        const size = [Math.round(width), Math.round(height)];
        const signature = JSON.stringify([size, store.brand, store.active]);

        if (signature === this.#painted) return;

        this.#painted = signature;

        try {
            this.#html = await this.picture.html(...size);
            this.frame.srcdoc = FRAME_STYLE + this.#html;
            this.element.dataset.drawn = "";
        } catch (error) {
            this.element.classList.add("failed");
            this.frame.replaceWith(h("p.insight-failed", {}, String(error?.message ?? error)));
        }
    }
}

export class InsightsView extends View {
    #cards = new Map();
    #owners = new WeakMap();
    #hidden = false;

    #seen = new IntersectionObserver((entries) => this.seen(entries));

    constructor(root) {
        super(root, ["active", "engine", "brand"]);

        insights.on("change", () => this.root.hidden || this.render());
        new ResizeObserver(() => this.root.hidden || this.repaint()).observe(this.root);
    }

    seen(entries) {
        const visible = entries.filter((entry) => entry.isIntersecting);

        visible.forEach((entry) => this.#owners.get(entry.target)?.render());
    }

    repaint() {
        this.#cards.forEach((card) => card.render());
    }

    toggle() {
        this.#hidden = !this.#hidden;
        this.render();
    }

    status() {
        const total = insights.detectors.length;

        const done = total - insights.waiting.size;

        if (insights.busy) return `Checking ${done} of ${total} detectors…`;

        const found = count(insights.shown.length);
        const rows = count(insights.dataset?.rows ?? 0);

        return `${found} findings from ${total} detectors on ${rows} rows`;
    }

    switcher() {
        const hidden = insights.hidden.length;

        if (!hidden) return null;

        const attributes = {
            type: "button",
            "aria-pressed": String(this.#hidden),
            onclick: () => this.toggle(),
        };

        const label = this.#hidden ? "Hide dismissed" : `Show ${count(hidden)} dismissed`;

        return h("button.tool.insights-hidden", attributes, label);
    }

    header() {
        const rescan = {
            type: "button",
            title: "Run every detector again",
            onclick: () => insights.scan(true),
        };

        return h(
            "header.insights-bar",
            {},
            h("h2", {}, "Insights"),
            h("span.insights-status", { role: "status" }, this.status()),
            h("span.spacer"),
            this.switcher(),
            h("button.tool", rescan, icon("reset"), h("span", {}, "Rescan")),
        );
    }

    card(insight, hidden, kept) {
        const key = `${store.active}:${insight.key}:${hidden}`;
        const known = this.#cards.get(key);
        const card = known ?? new Card(insight, insights.title(insight), hidden);

        if (!known) {
            this.#owners.set(card.element, card);
            this.#seen.observe(card.element);
        }

        kept.set(key, card);

        return card.element;
    }

    cards(list, hidden, kept) {
        return list.map((insight) => this.card(insight, hidden, kept));
    }

    empty() {
        return h("p.empty", {}, insights.busy ? LOOKING : NOTHING);
    }

    render() {
        if (store.active === null) return;

        insights.scan();

        const kept = new Map();
        const shown = this.cards(insights.shown, false, kept);
        const dismissed = this.#hidden ? this.cards(insights.hidden, true, kept) : [];

        this.#cards.forEach((card, key) => kept.has(key) || this.#seen.unobserve(card.element));
        this.#cards = kept;

        this.fill(
            this.header(),
            !shown.length && this.empty(),
            h("div.insights-grid", {}, shown),
            dismissed.length > 0 && h("h3.insights-section", {}, "Dismissed"),
            dismissed.length > 0 && h("div.insights-grid.dismissed", {}, dismissed),
        );
    }
}
