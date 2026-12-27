import { h, icon } from "../core/dom.js";
import { bytes, plural } from "../core/format.js";
import { publisher, sources } from "../commands/publish.js";
import { toasts } from "./toast.js";
import { Meter, ranked } from "./spark.js";

const PARTS = [
    ["page", "Pages"],
    ["image", "Images"],
    ["data", "Data"],
    ["engine", "Engine"],
];

const DATA = [
    ["snapshot", "A snapshot in the pages"],
    ["refresh", "Refresh from a URL"],
];

const share = (value, budget) => Math.min(100, Math.round((value / budget) * 1000) / 10);

class Choice {
    constructor(label, options, picked, changed) {
        this.label = label;
        this.picked = picked;
        this.changed = changed;
        this.buttons = new Map();
        this.element = h("div.segmented", { role: "radiogroup", "aria-label": label });

        this.options(options);
    }

    options(options) {
        this.buttons = new Map(options.map(([id, title]) => [id, this.button(id, title)]));
        this.element.replaceChildren(...this.buttons.values());
        this.paint();
    }

    button(id, title) {
        const attributes = {
            type: "button",
            role: "radio",
            onclick: () => this.pick(id),
        };

        return h("button", attributes, title);
    }

    pick(id) {
        if (this.buttons.get(id)?.disabled) return;

        this.picked = id;
        this.paint();
        this.changed(id);
    }

    disable(id, off) {
        const button = this.buttons.get(id);

        button && (button.disabled = off);
    }

    paint() {
        this.buttons.forEach((button, id) => {
            const on = id === this.picked;

            button.classList.toggle("on", on);
            button.setAttribute("aria-checked", on);
        });
    }
}

export class PublishDialog {
    #pieces = new Map();
    #plan = null;
    #ticket = 0;

    constructor(root) {
        this.root = root;
        this.what = new Choice("What", [], "chart", () => this.plan());
        this.format = new Choice("As", [], "file", () => this.plan());
        this.data = new Choice("Data", DATA, "snapshot", () => this.plan());

        this.name = h("input.publish-name", {
            placeholder: "Name of the page",
            "aria-label": "Name",
            oninput: () => this.plan(),
        });
        this.url = h("input.publish-url", {
            type: "url",
            placeholder: "https://example.org/report/data.json",
            "aria-label": "Data URL",
            oninput: () => this.plan(),
        });

        this.budget = h("div.publish-budget", { "aria-live": "polite" });
        this.conflict = h("div.publish-conflict", { role: "alert", hidden: true });
        this.snippets = h("div.publish-snippets", { hidden: true });
        const run = () => this.publish();

        this.action = h("button.tool.primary", { type: "button", onclick: run }, "Publish");

        this.dialog = h(
            "div.dialog.publish",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Publish",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Publish"),
            this.field("What", this.what.element),
            this.field("As", this.format.element),
            this.field("Name", this.name),
            this.field("Data", this.data.element, this.url),
            this.budget,
            this.conflict,
            this.snippets,
            this.footer(),
        );

        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    field(label, ...controls) {
        return h("div.publish-field", {}, h("span.publish-label", {}, label), ...controls);
    }

    footer() {
        const cancel = h("button.tool", { type: "button", onclick: () => this.close() }, "Close");

        return h("div.dialog-actions", {}, cancel, this.action);
    }

    get settings() {
        const refresh = this.data.picked === "refresh" ? this.url.value : "";

        return { name: this.name.value, refresh };
    }

    async open() {
        const formats = await publisher.formats();
        const counts = sources.all().map((source) => [source, source.charts().length]);
        const first = counts.find(([, n]) => n > 0)?.[0];

        this.what.options(counts.map(([source, n]) => [source.id, `${source.title} · ${n}`]));
        counts.forEach(([source, n]) => this.what.disable(source.id, n === 0));
        this.format.options(formats.map((format) => [format.id, format.title]));

        this.what.picked = first?.id ?? "chart";
        this.what.paint();
        this.#pieces.clear();
        this.snippets.hidden = true;
        this.root.hidden = false;
        this.action.focus();

        await this.plan();
    }

    close() {
        this.root.hidden = true;
    }

    async pieces() {
        const id = this.what.picked;

        if (!this.#pieces.has(id)) {
            const job = publisher.pieces(id);

            this.#pieces.set(id, job);
            job.catch(() => this.#pieces.delete(id));
        }

        return this.#pieces.get(id);
    }

    sync() {
        const site = this.format.picked === "site";

        this.data.disable("refresh", !site);
        site || this.data.picked === "snapshot" || this.data.pick("snapshot");
        this.url.hidden = this.data.picked !== "refresh";
    }

    async planned() {
        const pieces = await this.pieces();
        const plan = pieces.length ? await publisher.plan(this.format.picked, pieces, this.settings) : null;

        return { plan };
    }

    refused(problem) {
        return [
            h("span.publish-warning", { role: "alert" }, "These charts cannot be published"),
            h("span.publish-status", { translate: "no" }, problem),
        ];
    }

    async plan() {
        const ticket = ++this.#ticket;

        this.sync();
        this.conflict.hidden = true;
        this.budget.replaceChildren(h("span.publish-status", {}, "Measuring…"));

        const failed = (error) => ({ problem: String(error?.message ?? error) });
        const { plan, problem } = await this.planned().catch(failed);

        if (ticket !== this.#ticket) return;

        this.#plan = plan;
        this.action.disabled = !plan;
        this.budget.replaceChildren(...(problem ? this.refused(problem) : this.measure(plan)));
    }

    total(plan) {
        const total = `${bytes(plan.total)} of ${bytes(plan.budget)}`;
        const files = plural(plan.files.length, "file");
        const className = `publish-total${plan.over ? " over" : ""}`;

        return h(
            "div.publish-total",
            { className },
            h("strong", {}, total),
            h("span", {}, files),
            plan.over && h("span.publish-warning", {}, "Over the budget"),
        );
    }

    measure(plan) {
        if (!plan) return [h("span.publish-status", {}, "There is no chart to publish here")];

        const used = share(plan.total, plan.budget);
        const meter = new Meter(["Budget"], [used], "Size in percent of the budget");
        const rows = PARTS.map(([id, title]) => [title, plan.parts[id] ?? 0])
            .filter(([, size]) => size > 0)
            .map(([title, size]) => [title, size, bytes(size)]);

        return [this.total(plan), meter.element, ranked(rows, "Size of each part")];
    }

    clash(refused) {
        const files = refused.conflicts.map((path) => h("li", {}, path));
        const other = h("button.tool", { type: "button", onclick: () => this.publish() }, "Choose another folder…");
        const replace = h(
            "button.tool.publish-replace",
            { type: "button", onclick: () => this.publish(refused) },
            "Replace these files",
        );

        this.conflict.replaceChildren(
            h("strong", {}, "This folder already holds files with these names. Nothing was written."),
            h("p.publish-folder", { translate: "no" }, refused.path),
            h("ul.publish-files", { translate: "no", tabindex: "0", "aria-label": "Files already there" }, files),
            h("div.publish-choices", {}, replace, other),
        );
        this.snippets.hidden = true;
        this.conflict.hidden = false;
        this.conflict.scrollIntoView({ block: "nearest" });

        other.focus();
    }

    async publish(confirmed = null) {
        const failed = (error) => {
            toasts.error(error);

            return null;
        };
        const job = this.pieces().then((pieces) =>
            publisher.write(this.format.picked, pieces, this.settings, confirmed),
        );
        const written = await job.catch(failed);

        if (!written) return;
        if (written.conflicts) return this.clash(written);

        this.conflict.hidden = true;
        publisher.present(written);
    }

    copy(text) {
        navigator.clipboard.writeText(text).then(() => toasts.show("Copied"));
    }

    snippet({ title, text }) {
        const button = h(
            "button.icon-button",
            { type: "button", title: `Copy the ${title} snippet`, onclick: () => this.copy(text) },
            icon("copy"),
        );

        return h(
            "div.publish-snippet",
            {},
            h("span.publish-label", {}, title),
            h("pre", { translate: "no" }, text),
            button,
        );
    }

    show(charts) {
        const blocks = charts.map((chart) =>
            h(
                "section.publish-chart",
                {},
                h("strong", {}, chart.title),
                chart.snippets.map((s) => this.snippet(s)),
            ),
        );

        this.snippets.replaceChildren(h("h3.publish-heading", {}, "Embed"), ...blocks);
        this.snippets.hidden = false;
    }
}
