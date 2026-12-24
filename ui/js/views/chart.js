import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { PICK, tools } from "../commands/tools.js";
import { BRIDGE, camera, moves } from "../engine/camera.js";
import { crafter } from "../engine/craft.js";
import { draw, families } from "../engine/families.js";
import { CraftPanel } from "./craft.js";
import { View } from "./view.js";

const DEBOUNCE = 160;

const CRAFT = new Map([
    ["craft", (pick) => crafter.report(pick, pick)],
    ["craft-lost", (lost) => crafter.report(lost, null)],
    ["craft-drag", ({ dx, dy }) => crafter.dragging({ dx, dy })],
    ["craft-drop", ({ dx, dy }) => crafter.nudge(dx, dy)],
    ["craft-key", (key) => crafter.key(key)],
]);
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";

export class ChartView extends View {
    #timer = 0;
    #ticket = 0;
    #url = null;

    constructor(root, exporter) {
        super(root, ["chart", "active", "engine", "brand"]);
        this.exporter = exporter;
        this.frame = h("iframe.chart-frame", { title: "Chart preview", sandbox: "allow-scripts" });
        this.overlay = h("div.chart-overlay");
        this.pad = this.camera();
        this.toolbar = h("div.chart-tools", { role: "toolbar", "aria-label": "Chart tools" });
        this.note = h("form.chart-note", { hidden: true });
        this.stage = h("div.chart-stage", {}, this.frame, this.overlay, this.pad, this.toolbar, this.note);
        this.size = "";
        this.craft = new CraftPanel(this.stage, this.frame);
        new ResizeObserver(() => this.resized()).observe(this.frame);
        store.on("tool", () => this.tools());
        store.on("tool", () => this.crafting());
        store.on("chart", () => this.tools());
        crafter.on("select", () => crafter.send(this.frame));
        addEventListener("message", ({ source, data }) => {
            if (source !== this.frame.contentWindow) return;
            CRAFT.get(data?.sera)?.(data);
            if (data?.sera !== "pick") return;
            const tool = tools.get(store.tool);
            tool?.asks ? this.ask(tool, data) : tool?.pick(data);
        });
        this.tools();
    }

    crafting() {
        crafter.active || crafter.select(null);
        crafter.load().then(() => crafter.send(this.frame));
    }

    tools() {
        const active = tools.get(store.tool);
        this.toolbar.replaceChildren(
            ...tools.all().map((tool) =>
                h(
                    "button",
                    {
                        type: "button",
                        title: tool.title,
                        "aria-label": tool.title,
                        "aria-pressed": String(tool.on()),
                        className: ["chart-tool", tool.id, tool.on() && "on"].filter(Boolean).join(" "),
                        onclick: () => tool.run(this),
                    },
                    icon(tool.glyph),
                    tool.label && h("span", {}, tool.label),
                ),
            ),
        );
        this.note.hidden = !active?.hint;
        this.note.replaceChildren(h("small", {}, active?.hint ?? ""));
    }

    ask(tool, pick) {
        const text = h("input", { placeholder: `Note on ${pick.label}`, "aria-label": "Note" });
        this.note.hidden = false;
        this.note.onsubmit = (e) => {
            e.preventDefault();
            tool.note(pick, text.value.trim());
            this.tools();
        };
        this.note.replaceChildren(
            text,
            h("button.tool.primary", { type: "submit" }, "Add"),
            h("button.tool", { type: "button", onclick: () => this.tools() }, "Cancel"),
        );
        text.focus();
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
        const size = `${this.frame.clientWidth}x${this.frame.clientHeight}`;
        if (size !== this.size && this.frame.clientWidth > 0) {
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
        if (!family || store.active === null || !this.frame.clientWidth) {
            this.state("idle", "Pick a chart on the right");
            return;
        }
        this.state("busy", "Rendering");
        try {
            const html = await draw(Math.max(320, this.frame.clientWidth), Math.max(240, this.frame.clientHeight));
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
        const page = (spatial ? styled + BRIDGE : styled) + PICK + crafter.script();
        const previous = this.#url;
        this.#url = URL.createObjectURL(new Blob([page], { type: "text/html" }));
        this.frame.src = this.#url;
        previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
    }
}
