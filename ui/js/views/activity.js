import { dialog, listen } from "../core/ipc.js";
import { h } from "../core/dom.js";
import { journal } from "../commands/journal.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const DELAY = 200;
const FILTERS = [
    { name: "CSV", extensions: ["csv"] },
    { name: "JSON lines", extensions: ["jsonl"] },
    { name: "JSON", extensions: ["json"] },
];

const time = (at) => {
    const date = new Date(at);
    const today = new Date().toDateString() === date.toDateString();
    return today
        ? date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit", hourCycle: "h23" })
        : date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
};

const named = (detail) => String(detail).split(/[\\/]/).pop();

const choices = (all, label) => [
    h("option", { value: "" }, label),
    ...all.map(([value, text]) => h("option", { value }, text)),
];

export class ActivityPanel extends View {
    #timer = 0;
    #titles = new Map();
    #found = { entries: [], actors: [], total: 0 };

    constructor(root) {
        super(root);
        this.text = h("input.activity-search", {
            type: "search",
            placeholder: "Filter activity",
            "aria-label": "Filter activity",
            oninput: () => this.schedule(),
        });
        this.kind = h("select", { "aria-label": "Kind of activity", onchange: () => this.load() });
        this.actor = h("select", { "aria-label": "Person", onchange: () => this.load() });
        this.list = h("ol.activity-list");
        this.count = h("p.activity-count");
        this.save = h(
            "button.link",
            { type: "button", title: "Export the journal as CSV or JSON", onclick: () => this.export() },
            "Export…",
        );
    }

    async mount() {
        this.fill(
            this.text,
            h("div.activity-filters", {}, this.kind, this.actor),
            h("div.activity-meta", {}, this.count, this.save),
            this.list,
        );
        listen("journal", () => this.schedule()).catch(() => {});
        const kinds = await journal.kinds().catch(() => []);
        kinds.forEach((k) => this.#titles.set(k.id, k.title));
        this.kind.replaceChildren(...choices([...this.#titles], "All activity"));
        await this.load();
        return this;
    }

    schedule() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.load(), DELAY);
    }

    filter() {
        return { text: this.text.value, kind: this.kind.value, actor: this.actor.value };
    }

    async load() {
        this.#found = await journal.list(this.filter()).catch(() => this.#found);
        this.render();
    }

    entry(e, previous) {
        const same = previous?.actor === e.actor;
        return h(
            "li",
            {
                className: same ? "same" : "",
                title: `${new Date(e.at).toLocaleString()} · ${e.actor} (${e.role})`,
            },
            h("span.activity-time", { title: new Date(e.at).toLocaleString() }, time(e.at)),
            h("span.activity-kind", {}, this.#titles.get(e.kind) ?? e.kind),
            !same && h("span.activity-actor", { className: `activity-actor ${e.role}` }, e.actor),
            e.detail && h("span.activity-detail", { title: e.detail }, named(e.detail)),
        );
    }

    render() {
        const picked = this.actor.value;
        this.actor.replaceChildren(
            ...choices(
                this.#found.actors.map((a) => [a, a]),
                "Everyone",
            ),
        );
        this.actor.value = this.#found.actors.includes(picked) ? picked : "";
        const { entries, total } = this.#found;
        this.count.textContent = `${entries.length} shown · ${total} recorded`;
        this.list.replaceChildren(
            ...(entries.length
                ? entries.map((e, i) => this.entry(e, entries[i - 1]))
                : [h("li.empty", {}, "Nothing recorded yet.")]),
        );
    }

    async export() {
        const path = await dialog().save({ defaultPath: "activity.csv", filters: FILTERS });
        if (!path) return;
        const saved = await journal.export(path).catch((error) => toasts.error(error));
        saved && toasts.show(`Journal exported · ${saved.entries} entries`);
    }
}
