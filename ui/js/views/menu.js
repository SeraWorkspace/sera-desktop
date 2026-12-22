import { h } from "../core/dom.js";

const MARGIN = 4;

export class MenuEntry {
    constructor(title, run, enabled = true) {
        this.title = title;
        this.run = run;
        this.enabled = enabled;
    }
}

export class ContextMenu {
    constructor() {
        this.root = h("ul.context-menu", { role: "menu", hidden: true, onkeydown: (e) => this.key(e) });
        document.body.append(this.root);
        window.addEventListener("mousedown", (e) => this.root.contains(e.target) || this.close(), true);
        window.addEventListener("blur", () => this.close());
        window.addEventListener("resize", () => this.close());
    }

    get items() {
        return [...this.root.querySelectorAll("button:not(:disabled)")];
    }

    open(event, entries) {
        event.preventDefault();
        this.root.replaceChildren(
            ...entries.map((entry) =>
                h(
                    "li",
                    { role: "none" },
                    h(
                        "button",
                        {
                            type: "button",
                            role: "menuitem",
                            disabled: !entry.enabled,
                            onclick: () => {
                                this.close();
                                entry.run();
                            },
                        },
                        entry.title,
                    ),
                ),
            ),
        );
        this.root.hidden = false;
        const { width, height } = this.root.getBoundingClientRect();
        const left = Math.min(event.clientX, window.innerWidth - width - MARGIN);
        const top = Math.min(event.clientY, window.innerHeight - height - MARGIN);
        Object.assign(this.root.style, { left: `${Math.max(MARGIN, left)}px`, top: `${Math.max(MARGIN, top)}px` });
        this.items[0]?.focus();
    }

    below(anchor, entries) {
        const { left, bottom } = anchor.getBoundingClientRect();
        this.open({ preventDefault() {}, clientX: left, clientY: bottom + MARGIN }, entries);
    }

    close() {
        this.root.hidden = true;
    }

    key(event) {
        const items = this.items;
        const at = items.indexOf(document.activeElement);
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        if (event.key === "Escape") this.close();
        if (!step) return;
        event.preventDefault();
        items[(at + step + items.length) % items.length]?.focus();
    }
}

export const menu = new ContextMenu();
