import { fullscreen } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { deck, paint } from "../commands/present.js";
import { toasts } from "./toast.js";

const GAP = 12;
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";

const KEYS = new Map([
    ["ArrowRight", (view) => view.go(view.at + 1)],
    ["ArrowDown", (view) => view.go(view.at + 1)],
    ["PageDown", (view) => view.go(view.at + 1)],
    [" ", (view) => view.go(view.at + 1)],
    ["Enter", (view) => view.go(view.at + 1)],
    ["ArrowLeft", (view) => view.go(view.at - 1)],
    ["ArrowUp", (view) => view.go(view.at - 1)],
    ["PageUp", (view) => view.go(view.at - 1)],
    ["Backspace", (view) => view.go(view.at - 1)],
    ["Home", (view) => view.go(0)],
    ["End", (view) => view.go(view.slides.length - 1)],
    ["Escape", (view) => view.close()],
]);

export class PresentView {
    #ticket = 0;
    #urls = [];

    constructor(root) {
        this.root = root;
        this.slides = [];
        this.at = 0;
        this.heading = h("h1.present-title");
        this.subtitle = h("p.present-subtitle");
        this.count = h("span.present-count", { "aria-live": "polite" });
        this.stage = h("div.present-stage");
        this.previous = this.button("arrow-left", "Previous slide", () => this.go(this.at - 1));
        this.next = this.button("arrow-right", "Next slide", () => this.go(this.at + 1));
        this.dots = h("div.present-dots", { role: "tablist", "aria-label": "Slides" });
        this.root.setAttribute("role", "dialog");
        this.root.setAttribute("aria-modal", "true");
        this.root.setAttribute("aria-label", "Presentation");
        this.root.tabIndex = -1;
        this.root.append(
            h("header.present-head", {}, h("div", {}, this.heading, this.subtitle), this.count),
            this.stage,
            h(
                "footer.present-bar",
                {},
                this.previous,
                this.dots,
                this.next,
                this.button("x", "End the presentation (Esc)", () => this.close()),
            ),
        );
        this.root.addEventListener("keydown", (event) => {
            const run = KEYS.get(event.key);
            if (!run) return;
            event.preventDefault();
            run(this);
        });
        new ResizeObserver(() => this.root.hidden || this.paint()).observe(this.stage);
    }

    button(glyph, title, run) {
        return h("button.present-button", { type: "button", title, "aria-label": title, onclick: run }, icon(glyph));
    }

    get open() {
        return !this.root.hidden;
    }

    start() {
        this.slides = deck();
        if (!this.slides.length) {
            toasts.show("Build a chart or pin charts to the dashboard to present them");
            return;
        }
        this.at = 0;
        this.root.hidden = false;
        document.body.classList.add("presenting");
        Promise.resolve(fullscreen(true)).catch(() => {});
        this.root.focus();
        this.show();
    }

    close() {
        if (!this.open) return;
        this.root.hidden = true;
        document.body.classList.remove("presenting");
        Promise.resolve(fullscreen(false)).catch(() => {});
        this.#ticket++;
        this.release();
        this.stage.replaceChildren();
    }

    go(index) {
        const at = Math.max(0, Math.min(index, this.slides.length - 1));
        if (at === this.at) return;
        this.at = at;
        this.show();
    }

    show() {
        const slide = this.slides[this.at];
        this.heading.textContent = slide.title;
        this.subtitle.textContent = slide.subtitle;
        this.count.textContent = `${this.at + 1} / ${this.slides.length}`;
        this.previous.disabled = this.at === 0;
        this.next.disabled = this.at === this.slides.length - 1;
        this.dots.replaceChildren(
            ...this.slides.map((item, index) =>
                h("button.present-dot", {
                    type: "button",
                    role: "tab",
                    title: item.title,
                    "aria-label": `Slide ${index + 1}: ${item.title}`,
                    "aria-selected": String(index === this.at),
                    className: `present-dot${index === this.at ? " on" : ""}`,
                    onclick: () => this.go(index),
                }),
            ),
        );
        this.paint();
    }

    release() {
        this.#urls.forEach((url) => URL.revokeObjectURL(url));
        this.#urls = [];
    }

    async paint() {
        const slide = this.slides[this.at];
        const width = this.stage.clientWidth;
        const height = this.stage.clientHeight;
        if (!slide || !width || !height) return;
        const ticket = ++this.#ticket;
        const panels = slide.panels().map((panel) => ({
            panel,
            box: {
                left: panel.x * (width + GAP),
                top: panel.y * (height + GAP),
                width: panel.w * (width + GAP) - GAP,
                height: panel.h * (height + GAP) - GAP,
            },
        }));
        const frames = panels.map(({ box }) =>
            h("iframe.present-frame", {
                title: slide.title,
                sandbox: "allow-scripts",
                style: Object.fromEntries(Object.entries(box).map(([side, value]) => [side, `${value}px`])),
            }),
        );
        const pages = await Promise.all(
            panels.map(({ panel, box }) =>
                paint(panel, Math.round(box.width), Math.round(box.height)).catch(
                    (error) => `<p style="font:14px system-ui;color:#c5383f">${String(error?.message ?? error)}</p>`,
                ),
            ),
        );
        if (ticket !== this.#ticket) return;
        this.release();
        frames.forEach((frame, index) => {
            const url = URL.createObjectURL(new Blob([FRAME_STYLE + pages[index]], { type: "text/html" }));
            this.#urls.push(url);
            frame.src = url;
        });
        this.stage.replaceChildren(...frames);
    }
}
