import { h, icon } from "../core/dom.js";
import { preferences } from "../layout/preferences.js";

const STEP = 24;

export class Shelf {
    constructor(id, title, { height = 320, min = 120, max = 900 } = {}) {
        this.id = id;
        this.title = title;
        this.fallback = { open: true, height };
        this.min = min;
        this.max = max;
    }

    get key() {
        return `shelf.${this.id}`;
    }

    get state() {
        return { ...this.fallback, ...preferences.get(this.key, this.fallback) };
    }

    save(patch) {
        preferences.set(this.key, { ...this.state, ...patch });
    }

    clamp(height) {
        return Math.round(Math.min(this.max, Math.max(this.min, height)));
    }

    toggle(shelf) {
        const open = !this.state.open;
        this.save({ open });
        shelf.classList.toggle("closed", !open);
        shelf.querySelector(".shelf-head").setAttribute("aria-expanded", String(open));
    }

    size(body, grip, height) {
        const next = this.clamp(height);
        body.style.height = `${next}px`;
        grip.setAttribute("aria-valuenow", String(next));
        this.save({ height: next });
    }

    nudge(body, grip, event) {
        const height = this.state.height;
        const sizes = {
            ArrowUp: height - STEP,
            ArrowDown: height + STEP,
            Home: this.min,
            End: this.max,
        };
        if (!(event.key in sizes)) return;
        event.preventDefault();
        this.size(body, grip, sizes[event.key]);
    }

    drag(body, grip, event) {
        event.preventDefault();
        const origin = event.clientY;
        const height = body.getBoundingClientRect().height;
        grip.setPointerCapture(event.pointerId);
        document.body.classList.add("resizing-rows");
        const move = (e) => this.size(body, grip, height + e.clientY - origin);
        grip.addEventListener("pointermove", move);
        grip.addEventListener(
            "pointerup",
            () => {
                grip.removeEventListener("pointermove", move);
                document.body.classList.remove("resizing-rows");
            },
            { once: true },
        );
    }

    render(...children) {
        const { open, height } = this.state;
        const body = h("div.shelf-body", { id: `shelf-${this.id}` }, children);
        body.style.height = `${this.clamp(height)}px`;
        const grip = h("div.shelf-grip", {
            role: "separator",
            tabIndex: 0,
            title: `Drag to resize ${this.title.toLowerCase()}`,
            "aria-label": `Resize ${this.title.toLowerCase()}`,
            "aria-orientation": "horizontal",
            "aria-controls": body.id,
            "aria-valuemin": String(this.min),
            "aria-valuemax": String(this.max),
            "aria-valuenow": String(this.clamp(height)),
        });
        grip.addEventListener("pointerdown", (event) => this.drag(body, grip, event));
        grip.addEventListener("keydown", (event) => this.nudge(body, grip, event));
        grip.addEventListener("dblclick", () => this.size(body, grip, this.fallback.height));
        const shelf = h(
            "section.shelf",
            { className: `shelf${open ? "" : " closed"}`, dataset: { shelf: this.id } },
            h(
                "button.shelf-head.section-title",
                {
                    type: "button",
                    "aria-expanded": String(open),
                    "aria-controls": body.id,
                    onclick: () => this.toggle(shelf),
                },
                icon("chevron"),
                h("span", {}, this.title),
            ),
            body,
            grip,
        );
        return shelf;
    }
}
