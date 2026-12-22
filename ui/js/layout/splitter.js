import { MAX, MIN, layout } from "./layout.js";

const STEP = 16;

export class Splitter {
    constructor(node, dock, direction) {
        this.node = node;
        this.dock = dock;
        this.direction = direction;
        node.addEventListener("pointerdown", (event) => this.start(event));
        node.addEventListener("dblclick", () => layout.resize(dock, direction > 0 ? 248 : 320));
        node.tabIndex = 0;
        node.setAttribute("aria-label", `Resize the ${dock} panels`);
        node.addEventListener("keydown", (event) => this.key(event));
        layout.on("sizes", () => this.value());
        this.value();
    }

    value() {
        this.node.setAttribute("aria-valuenow", String(layout.state.sizes[this.dock]));
        this.node.setAttribute("aria-valuemin", String(MIN));
        this.node.setAttribute("aria-valuemax", String(MAX));
    }

    key(event) {
        const width = layout.state.sizes[this.dock];
        const sizes = {
            ArrowLeft: width - STEP * this.direction,
            ArrowRight: width + STEP * this.direction,
            Home: MIN,
            End: MAX,
        };
        if (!(event.key in sizes)) return;
        event.preventDefault();
        layout.resize(this.dock, sizes[event.key]);
    }

    start(event) {
        event.preventDefault();
        const origin = event.clientX;
        const width = layout.state.sizes[this.dock];
        this.node.setPointerCapture(event.pointerId);
        document.body.classList.add("resizing");
        const move = (e) => layout.resize(this.dock, width + (e.clientX - origin) * this.direction);
        const stop = () => {
            this.node.removeEventListener("pointermove", move);
            document.body.classList.remove("resizing");
        };
        this.node.addEventListener("pointermove", move);
        this.node.addEventListener("pointerup", stop, { once: true });
    }
}
