import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";

export class Linking {
    constructor(id, title) {
        this.id = id;
        this.title = title;
    }

    narrow(chart) {
        return chart;
    }
}

export class Highlight extends Linking {
    narrow(chart, pick) {
        return { ...chart, focus: pick.value };
    }
}

export class Filter extends Linking {
    narrow(chart, pick, own) {
        if (own) return { ...chart, focus: pick.value };
        const step = {
            action: "keep_where",
            enabled: true,
            column: pick.column,
            operator: "eq",
            value: pick.value,
            targets: [],
            rows: [],
        };
        return { ...chart, where: [...(chart.where ?? []), step] };
    }
}

export const linkings = new Registry();

linkings.register(new Linking("off", "Off"));
linkings.register(new Highlight("highlight", "Highlight"));
linkings.register(new Filter("filter", "Filter"));

const BRIDGE = `<script>addEventListener("click",(e)=>{const n=e.target.closest("[data-lbl]");n&&parent.postMessage({sera:"pick",label:n.getAttribute("data-lbl")},"*")},true)</script>`;

class Link {
    get mode() {
        return linkings.get(store.link.mode) ?? linkings.get("off");
    }

    get bridge() {
        return store.link.mode === "off" ? "" : BRIDGE;
    }

    use(mode) {
        store.set({ link: { mode, pick: mode === "off" ? null : store.link.pick } });
    }

    pick(tile, value) {
        const column = tile.chart.bindings?.labels ?? tile.chart.bindings?.x;
        if (store.link.mode === "off" || !column) return;
        const same = store.link.pick?.key === tile.key && store.link.pick?.value === value;
        store.set({
            link: { ...store.link, pick: same ? null : { key: tile.key, dataset: tile.dataset, column, value } },
        });
    }

    clear() {
        store.set({ link: { ...store.link, pick: null } });
    }

    chart(tile) {
        const pick = store.link.pick;
        if (!pick || pick.dataset !== tile.dataset) return tile.chart;
        return this.mode.narrow(tile.chart, pick, pick.key === tile.key);
    }
}

export const link = new Link();
