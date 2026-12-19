import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { engine } from "../engine/engine.js";
import { families } from "../engine/families.js";
import { View } from "./view.js";

const DEBOUNCE = 160;
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";

export class ChartView extends View {
    #timer = 0;
    #ticket = 0;
    #url = null;

    constructor(root) {
        super(root, ["chart", "active"]);
        this.frame = h("iframe.chart-frame", { title: "Chart preview", sandbox: "allow-scripts" });
        this.overlay = h("div.chart-overlay");
        this.stage = h("div.chart-stage", {}, this.frame, this.overlay);
        this.size = "";
        new ResizeObserver(() => this.resized()).observe(this.stage);
    }

    render() {
        this.root.contains(this.stage) || this.fill(this.stage);
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.draw(), DEBOUNCE);
    }

    resized() {
        const size = `${this.stage.clientWidth}x${this.stage.clientHeight}`;
        if (size !== this.size && this.stage.clientWidth > 0) {
            this.size = size;
            this.render();
        }
    }

    state(kind, message) {
        this.overlay.className = `chart-overlay ${kind}`;
        this.overlay.replaceChildren(
            ...(message ? [icon(kind === "error" ? "alert" : "chart"), h("span", {}, message)] : []),
        );
    }

    async draw() {
        const ticket = ++this.#ticket;
        const family = families.get(store.chart.family);
        if (!family || store.active === null || !this.stage.clientWidth) {
            this.state("idle", "Pick a chart on the right");
            return;
        }
        this.state("busy", "Rendering");
        try {
            const chart = { ...store.chart, title: store.chart.title || store.dataset.name.replace(/\.\w+$/, "") };
            const kwargs = {
                ...(await family.kwargs(store.active, chart)),
                width: Math.max(320, this.stage.clientWidth),
                height: Math.max(240, this.stage.clientHeight),
            };
            const html = await engine.render(family.builder, kwargs);
            if (ticket !== this.#ticket) return;
            this.show(html);
            this.state("ready");
        } catch (error) {
            if (ticket === this.#ticket) this.state("error", String(error?.message ?? error));
        }
    }

    show(html) {
        store.set({ rendered: html });
        const page = /<\/head>/i.test(html) ? html.replace(/<\/head>/i, `${FRAME_STYLE}</head>`) : FRAME_STYLE + html;
        const previous = this.#url;
        this.#url = URL.createObjectURL(new Blob([page], { type: "text/html" }));
        this.frame.src = this.#url;
        previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
    }
}
