import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { families } from "./families.js";

function bridge() {
    const target = () => {
        const canvas = document.querySelector("canvas[id]");
        return (canvas && document.getElementById(canvas.id.slice(0, -1))) ?? canvas?.parentElement ?? document.body;
    };
    const centre = (node) => {
        const box = node.getBoundingClientRect();
        return { clientX: box.left + box.width / 2, clientY: box.top + box.height / 2 };
    };
    const steps = {
        key: ({ key, hold = 0 }) => {
            document.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true }));
            setTimeout(() => document.dispatchEvent(new KeyboardEvent("keyup", { key, bubbles: true })), hold);
        },
        wheel: ({ delta }) =>
            target().dispatchEvent(
                new WheelEvent("wheel", { deltaY: delta, bubbles: true, cancelable: true, ...centre(target()) }),
            ),
        drag: ({ dx, dy }) => {
            const node = target();
            const from = centre(node);
            const at = { clientX: from.clientX + dx, clientY: from.clientY + dy };
            node.dispatchEvent(
                new MouseEvent("mousedown", { ...from, shiftKey: true, bubbles: true, cancelable: true }),
            );
            window.dispatchEvent(new MouseEvent("mousemove", { ...at, shiftKey: true, bubbles: true }));
            window.dispatchEvent(new MouseEvent("mouseup", { ...at, shiftKey: true, bubbles: true }));
        },
        reset: () => target().dispatchEvent(new MouseEvent("dblclick", { ...centre(target()), bubbles: true })),
    };
    addEventListener("message", ({ data }) => {
        if (data?.sera !== "camera") return;
        data.steps.forEach((step) => steps[step.kind]?.(step));
    });
}

export const BRIDGE = `<script>(${bridge})()</script>`;

export class Move {
    constructor(id, title, glyph, steps, group = "view") {
        this.id = id;
        this.group = group;
        this.title = title;
        this.glyph = glyph;
        this.steps = steps;
    }

    send(frame) {
        frame.contentWindow?.postMessage({ sera: "camera", steps: this.steps }, "*");
    }
}

export class Orbit extends Move {
    constructor(id, title, glyph, key) {
        super(id, title, glyph, [{ kind: "key", key, hold: 260 }], "orbit");
    }
}

export class Zoom extends Move {
    constructor(id, title, glyph, delta) {
        super(id, title, glyph, [{ kind: "wheel", delta }], "zoom");
    }
}

export class Pan extends Move {
    constructor(id, title, glyph, dx, dy) {
        super(id, title, glyph, [{ kind: "drag", dx, dy }], "pan");
    }
}

export const moves = new Registry();

moves.register(new Orbit("orbit-left", "Orbit left", "arrow-left", "ArrowLeft"));
moves.register(new Orbit("orbit-right", "Orbit right", "arrow-right", "ArrowRight"));
moves.register(new Orbit("orbit-up", "Orbit up", "arrow-up", "ArrowUp"));
moves.register(new Orbit("orbit-down", "Orbit down", "arrow-down", "ArrowDown"));
moves.register(new Zoom("zoom-in", "Zoom in", "zoom-in", -120));
moves.register(new Zoom("zoom-out", "Zoom out", "zoom-out", 120));
moves.register(new Pan("pan-left", "Pan left", "chevron-left", -60, 0));
moves.register(new Pan("pan-right", "Pan right", "chevron-right", 60, 0));
moves.register(new Pan("pan-up", "Pan up", "chevron-up", 0, -60));
moves.register(new Pan("pan-down", "Pan down", "chevron", 0, 60));
moves.register(new Move("spin", "Toggle auto-rotation", "spin", [{ kind: "key", key: " " }]));
moves.register(new Move("reset", "Reset camera", "reset", [{ kind: "reset" }]));

class Camera {
    get available() {
        return Boolean(families.get(store.chart.family)?.spatial && store.rendered && store.mode === "chart");
    }

    move(id, frame = document.querySelector(".chart-frame")) {
        frame && moves.get(id)?.send(frame);
    }
}

export const camera = new Camera();
