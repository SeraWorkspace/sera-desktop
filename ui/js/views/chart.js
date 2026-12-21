import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { BRIDGE, camera, moves } from "../engine/camera.js";
import { draw, families } from "../engine/families.js";
import { View } from "./view.js";

const DEBOUNCE = 160;
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";

export class ChartView extends View {
    #timer = 0;
    #ticket = 0;
    #url = null;

    constructor(root) {
        super(root, ["chart", "active", "engine", "brand"]);
        this.frame = h("iframe.chart-frame", { title: "Chart preview", sandbox: "allow-scripts" });
        this.overlay = h("div.chart-overlay");
        this.pad = this.camera();
        this.stage = h("div.chart-stage", {}, this.frame, this.overlay, this.pad);
        this.size = "";
        new ResizeObserver(() => this.resized()).observe(this.stage);
    }

    camera() {
        const groups = Map.groupBy(moves.all(), (move) => move.group);
        return h(
            "div.camera-pad",
            { hidden: true, role: "toolbar", "aria-label": "3D camera" },
            [...groups.entries()].map(([group, list]) =>
                h(
                    `div.camera-${group}`,
                    {},
                    list.map((move) =>
                        h(
                            `button.camera-move.${move.id}`,
                            {
                                title: move.title,
                                "aria-label": move.title,
                                onclick: () => camera.move(move.id, this.frame),
                            },
                            icon(move.glyph),
                        ),
                    ),
                ),
            ),
        );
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
            const html = await draw(Math.max(320, this.stage.clientWidth), Math.max(240, this.stage.clientHeight));
            if (ticket !== this.#ticket) return;
            this.show(html, family.spatial);
            this.state("ready");
        } catch (error) {
            if (ticket === this.#ticket) this.state("error", String(error?.message ?? error));
        }
    }

    show(html, spatial = false) {
        store.set({ rendered: html });
        this.pad.hidden = !spatial;
        const styled = /<\/head>/i.test(html) ? html.replace(/<\/head>/i, `${FRAME_STYLE}</head>`) : FRAME_STYLE + html;
        const page = spatial ? styled + BRIDGE : styled;
        const previous = this.#url;
        this.#url = URL.createObjectURL(new Blob([page], { type: "text/html" }));
        this.frame.src = this.#url;
        previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
    }
}
