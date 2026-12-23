import { h, icon } from "../core/dom.js";
import { count, fixed } from "../core/format.js";
import { store } from "../core/store.js";
import { cardActions, chartOf, insights, plain } from "../commands/insights.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { draw } from "../engine/families.js";
import { View } from "./view.js";

const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";
const QUIET = [{ name: "no_title", args: {}, enabled: true }];

function statement(text) {
    return text.split("`").map((part, index) => (index % 2 ? h("code", { translate: "no" }, part) : part));
}

function figure(value) {
    if (Math.abs(value) >= 1000) return count(Math.round(value));
    if (Number.isInteger(value)) return String(value);
    return fixed(value, Math.abs(value) >= 1 ? 2 : 3);
}

class Card {
    #html = "";
    #painted = "";

    constructor(insight, title, hidden) {
        this.insight = insight;
        this.hidden = hidden;
        this.frame = h("iframe.insight-frame", { title: plain(insight.statement), sandbox: "allow-scripts" });
        this.element = h(
            "article.insight",
            { dataset: { detector: insight.detector, key: insight.key } },
            h(
                "header.insight-head",
                {},
                h("span.insight-kind", {}, title),
                h("span.insight-score", { title: "Strength of the finding, from 0 to 1" }, fixed(insight.score, 2)),
            ),
            h("p.insight-statement", {}, statement(insight.statement)),
            h("div.insight-chart", {}, this.frame),
            this.proof(),
            h("footer.insight-actions", {}, this.actions()),
        );
    }

    proof() {
        const { insight } = this;
        const cited = insight.columns.length ? ` · ${insight.columns.join(", ")}` : "";
        return h(
            "details.insight-proof",
            {},
            h("summary", {}, h("span", {}, insight.test), h("small", {}, `${count(insight.cited)} rows${cited}`)),
            h(
                "dl",
                {},
                insight.numbers.flatMap((n) => [h("dt", {}, n.name), h("dd", {}, figure(n.value))]),
            ),
        );
    }

    actions() {
        return cardActions
            .all()
            .filter((action) => action.enabled(this.insight, this.hidden))
            .map((action) =>
                h(
                    `button.tool.insight-${action.id}`,
                    {
                        type: "button",
                        title: action.title,
                        "aria-label": action.title,
                        onclick: () => action.run(this.insight, this.#html),
                    },
                    icon(action.glyph),
                    action.id === "open" ? h("span", {}, "Open") : null,
                ),
            );
    }

    async render() {
        const { width, height } = this.frame.getBoundingClientRect();
        if (!width || !height || store.engine !== "ready") return;
        const size = [Math.round(width), Math.round(height)];
        const signature = JSON.stringify([size, store.brand, store.active]);
        if (signature === this.#painted) return;
        this.#painted = signature;
        try {
            this.#html = await this.paint(...size);
            this.frame.srcdoc = FRAME_STYLE + this.#html;
            this.element.dataset.drawn = "";
        } catch (error) {
            this.element.classList.add("failed");
            this.frame.replaceWith(h("p.insight-failed", {}, String(error?.message ?? error)));
        }
    }

    async paint(width, height) {
        const { chart, figure: drawn, columns } = this.insight;
        if (chart && !drawn)
            return engine.apply(
                await draw(width, height, { ...chartOf(this.insight), title: " ", methods: QUIET }, store.active),
                "no_title",
                {},
            );
        const labels = drawn.labels.length ? drawn.labels : drawn.values.map(() => columns[0]);
        const page = await engine.render(drawn.family, { labels, values: drawn.values, width, height });
        return [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET].reduce(
            (html, call) => engine.apply(html, call.name, call.args),
            page,
        );
    }
}

export class InsightsView extends View {
    #cards = new Map();
    #owners = new WeakMap();
    #seen = new IntersectionObserver((entries) =>
        entries.filter((entry) => entry.isIntersecting).forEach((entry) => this.#owners.get(entry.target)?.render()),
    );
    #hidden = false;

    constructor(root) {
        super(root, ["active", "engine", "brand"]);
        insights.on("change", () => this.root.hidden || this.render());
        new ResizeObserver(() => this.root.hidden || this.repaint()).observe(this.root);
    }

    repaint() {
        this.#cards.forEach((card) => card.render());
    }

    toggle() {
        this.#hidden = !this.#hidden;
        this.render();
    }

    header() {
        const total = insights.detectors.length;
        const done = total - insights.waiting.size;
        const hidden = insights.hidden.length;
        return h(
            "header.insights-bar",
            {},
            h("h2", {}, "Insights"),
            h(
                "span.insights-status",
                { role: "status" },
                insights.busy
                    ? `Checking ${done} of ${total} detectors…`
                    : `${count(insights.shown.length)} findings from ${total} detectors on ${count(insights.dataset?.rows ?? 0)} rows`,
            ),
            h("span.spacer"),
            hidden > 0 &&
                h(
                    "button.tool.insights-hidden",
                    { type: "button", "aria-pressed": String(this.#hidden), onclick: () => this.toggle() },
                    this.#hidden ? "Hide dismissed" : `Show ${count(hidden)} dismissed`,
                ),
            h(
                "button.tool",
                { type: "button", title: "Run every detector again", onclick: () => insights.scan(true) },
                icon("reset"),
                h("span", {}, "Rescan"),
            ),
        );
    }

    cards(list, hidden, kept) {
        return list.map((insight) => {
            const key = `${store.active}:${insight.key}:${hidden}`;
            const card = this.#cards.get(key) ?? new Card(insight, insights.title(insight), hidden);
            this.#cards.has(key) || (this.#owners.set(card.element, card), this.#seen.observe(card.element));
            kept.set(key, card);
            return card.element;
        });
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
            !shown.length &&
                h("p.empty", {}, insights.busy ? "Looking for notable facts…" : "Nothing stands out in this data yet."),
            h("div.insights-grid", {}, shown),
            dismissed.length > 0 && h("h3.insights-section", {}, "Dismissed"),
            dismissed.length > 0 && h("div.insights-grid.dismissed", {}, dismissed),
        );
    }
}
