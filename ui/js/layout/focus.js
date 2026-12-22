import { Registry } from "../core/registry.js";

const FOCUSABLE =
    "button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex='-1'])";

const ROVING = new Map([
    ["ArrowRight", 1],
    ["ArrowDown", 1],
    ["ArrowLeft", -1],
    ["ArrowUp", -1],
]);

export class Region {
    constructor(id, title, selector) {
        this.id = id;
        this.title = title;
        this.selector = selector;
    }

    get node() {
        return document.querySelector(this.selector);
    }

    get targets() {
        const node = this.node;
        if (!node || node.hidden || !node.getClientRects().length) return [];
        return [...node.querySelectorAll(FOCUSABLE)].filter(
            (el) => el.getClientRects().length && !el.closest("[hidden]"),
        );
    }

    enter() {
        const [first] = this.targets;
        first?.focus();
        return Boolean(first);
    }
}

export const regions = new Registry();

regions.register(new Region("toolbar", "Toolbar", "#toolbar"));
regions.register(new Region("left", "Left panels", "#dock-left"));
regions.register(new Region("main", "Workspace", "main.main"));
regions.register(new Region("right", "Right panels", "#dock-right"));
regions.register(new Region("status", "Status bar", "#status"));

class Focus {
    cycle(by = 1) {
        const all = regions.all();
        const current = all.findIndex((region) => region.node?.contains(document.activeElement));
        for (let step = 1; step <= all.length; step++) {
            const region = all[(current + by * step + all.length * step) % all.length];
            if (region.enter()) return region;
        }
        return null;
    }

    rove(event) {
        const by = ROVING.get(event.key) ?? (event.key === "Home" || event.key === "End" ? 0 : null);
        const tab = event.target.closest?.("[role=tab]");
        const list = tab?.closest("[role=tablist]");
        if (by === null || !list || event.altKey || event.ctrlKey || event.metaKey) return;
        const tabs = [...list.querySelectorAll("[role=tab]")].filter(
            (el) => !el.disabled && el.getClientRects().length,
        );
        const at = tabs.indexOf(tab);
        const next =
            event.key === "Home"
                ? tabs[0]
                : event.key === "End"
                  ? tabs.at(-1)
                  : tabs[(at + by + tabs.length) % tabs.length];
        if (!next || next === tab) return;
        event.preventDefault();
        next.focus();
        next.click();
    }

    start() {
        document.addEventListener("keydown", (event) => this.rove(event));
    }
}

export const focus = new Focus();
