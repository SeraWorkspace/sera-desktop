import { layout } from "./layout.js";

export class Splitter {
    constructor(node, dock, direction) {
        this.node = node;
        this.dock = dock;
        this.direction = direction;
        node.addEventListener("pointerdown", (event) => this.start(event));
        node.addEventListener("dblclick", () => layout.resize(dock, direction > 0 ? 248 : 320));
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
