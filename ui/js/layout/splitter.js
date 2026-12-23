import { MAX, MIN, layout } from "./layout.js";

const MIN_PANEL = 72;
const STEP = 16;

class Handle {
    constructor(node, axis) {
        this.node = node;
        this.axis = axis;
        node.addEventListener("pointerdown", (event) => this.start(event));
        node.addEventListener("dblclick", () => this.reset());
    }

    start(event) {
        if (event.button !== 0) return;
        event.preventDefault();
        const move = this.begin(event);
        this.node.setPointerCapture(event.pointerId);
        document.body.classList.add("resizing");
        document.body.dataset.resizing = this.axis;
        const stop = () => {
            this.node.removeEventListener("pointermove", move);
            document.body.classList.remove("resizing");
            delete document.body.dataset.resizing;
        };
        this.node.addEventListener("pointermove", move);
        this.node.addEventListener("pointerup", stop, { once: true });
    }

    begin() {
        return () => {};
    }

    reset() {}
}

export class Splitter extends Handle {
    constructor(node, dock, direction) {
        super(node, "x");
        this.dock = dock;
        this.direction = direction;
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

    begin(event) {
        const origin = event.clientX;
        const width = layout.state.sizes[this.dock];
        return (e) => layout.resize(this.dock, width + (e.clientX - origin) * this.direction);
    }

    reset() {
        layout.resize(this.dock, this.direction > 0 ? 248 : 320);
    }
}

export class Divider extends Handle {
    constructor(node, above, below) {
        super(node, "y");
        this.above = above;
        this.below = below;
    }

    begin(event) {
        const origin = event.clientY;
        const [top, bottom] = [this.above, this.below].map((id) => this.section(id).getBoundingClientRect().height);
        const [a, b] = [this.above, this.below].map((id) => layout.weight(id));
        const span = top + bottom;
        return (e) => {
            const height = Math.min(span - MIN_PANEL, Math.max(MIN_PANEL, top + e.clientY - origin));
            layout.weigh({ [this.above]: ((a + b) * height) / span, [this.below]: ((a + b) * (span - height)) / span });
        };
    }

    section(id) {
        return this.node.parentElement.querySelector(`.panel[data-panel="${id}"]`);
    }

    reset() {
        layout.unweigh(this.above, this.below);
    }
}
