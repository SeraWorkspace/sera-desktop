import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { store } from "../core/store.js";
import { time } from "../commands/timeline.js";
import { GlyphKind, glyph, glyphs } from "./glyph.js";
import { View } from "./view.js";

const STAMP = { dateStyle: "medium", timeStyle: "medium" };

const EMPTY =
    "Changes to the project are recorded here as moments a few seconds after they happen. " +
    "Restore, compare or branch from any of them.";

const EXACT = "Restored exactly: every table matches the fingerprint recorded with this moment.";

const DRIFTED = "Restored, but a table differs from the fingerprint recorded with this moment.";

const ERASE =
    "This deletes the moments, the checkpoints and the copies of the data kept with them, and cannot be undone. " +
    "Copies an open dataset reads stay; a saved project that reads a restored copy will no longer find it.";

const VERDICTS = {
    true: ["exact", EXACT],
    false: ["drifted", DRIFTED],
};

const when = (ms) => new Date(ms).toLocaleString(undefined, STAMP);

const hex = (color) => `#${Number(color).toString(16).padStart(6, "0")}`;

const titled = (change) => (change.dataset ? `${change.title} · ${change.dataset}` : change.title);

class Moments extends GlyphKind {
    constructor(id) {
        super(id, "bar", { tones: ["--chart-mark-soft", "--chart-focus"] });
    }

    methods(data, colors, tone) {
        const focus = data.focus ?? -1;
        const plain = super.methods(data, colors, tone);

        if (focus < 0) return plain;

        const color = hex(colors["--chart-focus"]);
        const flat = `svg [data-idx="${focus}"]{filter:none!important}`;

        return [...plain, ["highlight", { index: focus, color }], ["inject_css", { css: flat }]];
    }

    describe(data, index) {
        return data.shown[index];
    }
}

glyphs.register(new Moments("moments"));

const button = (label, glyphName, { title = "", disabled = false, run }) =>
    h("button.tool", { type: "button", title, disabled, onclick: run }, icon(glyphName), label);

export class TimelinePanel extends View {
    constructor(root) {
        super(root, ["timeline", "travel", "live", "active"]);

        store.on("scrub", () => this.scrubbed());

        this.slider = h("input.timeline-scrub", {
            type: "range",
            min: 0,
            step: 1,
            "aria-label": "Scrub through the moments",
            oninput: (e) => this.pick(time.line[Number(e.target.value)]),
        });
        this.marks = h("div.timeline-marks");
        this.track = h("div.timeline-chart", {}, this.marks, this.slider);
        this.detail = h("div.timeline-detail");

        this.name = h("input.timeline-name", {
            placeholder: "Name this moment",
            "aria-label": "Checkpoint name",
            onkeydown: (e) => e.key === "Enter" && this.checkpoint(),
        });
        this.recording = h("input", {
            type: "checkbox",
            onchange: (e) => time.keep(e.target.checked),
        });
        this.warning = h(
            "div.timeline-erase",
            { hidden: true, role: "group", "aria-label": "Erase the timeline" },
            h("p", {}, ERASE),
            h(
                "div.timeline-choices",
                {},
                button("Erase this project's timeline", "x", { run: () => this.erase(false) }),
                button("Erase every timeline", "x", { run: () => this.erase(true) }),
                button("Cancel", "x", { run: () => this.warn(false) }),
            ),
        );
        this.eraser = button("Erase…", "x", { run: () => this.warn(this.warning.hidden) });
        this.storage = h(
            "div.timeline-storage",
            {},
            h("label.timeline-recording", {}, this.recording, h("span", {}, "Record changes")),
            this.eraser,
            this.warning,
        );
        this.branchName = h("input.timeline-name", {
            placeholder: "Branch name",
            "aria-label": "Branch name",
            onkeydown: (e) => e.key === "Enter" && this.branch(),
        });
    }

    get picked() {
        const line = time.line;
        const scrubbed = line.find((moment) => moment.id === store.scrub);

        return scrubbed ?? time.head ?? line.at(-1) ?? null;
    }

    pick(moment) {
        store.set({ scrub: moment?.id ?? null });
    }

    warn(on) {
        this.warning.hidden = !on;
        on && this.warning.scrollIntoView({ block: "nearest" });
    }

    async erase(every) {
        this.warn(false);

        await time.erase(every);
    }

    async checkpoint() {
        const moment = this.picked;

        await time.checkpoint(this.name.value, moment?.head ? null : moment);
        this.name.value = "";
    }

    async branch() {
        const moment = this.picked;

        moment && (await time.branch(moment, this.branchName.value));
        this.branchName.value = "";
    }

    data(line, at) {
        return {
            labels: line.map((_, index) => `${index + 1}`),
            values: line.map((moment) => Math.max(1, moment.changes.length)),
            shown: line.map((moment) => `${time.label(moment)} · ${when(moment.at)}`),
            focus: at,
        };
    }

    chart(line, at) {
        const data = this.data(line, at);
        const options = {
            label: `${count(line.length)} moments of the ${store.timeline.branch} branch`,
            tone: "--chart-mark-soft",
            pick: (index) => this.pick(line[index]),
        };

        this.marks.replaceChildren(glyph("moments", data, options));

        this.slider.max = Math.max(0, line.length - 1);
        String(at) === this.slider.value || (this.slider.value = String(at));
        this.slider.setAttribute("aria-valuetext", data.shown[at] ?? "");

        return this.track;
    }

    scrubbed() {
        const line = time.line;
        const moment = this.picked;

        if (!store.timeline || !moment || !this.root.contains(this.detail)) return this.render();

        this.chart(line, Math.max(0, line.indexOf(moment)));
        this.detail.replaceChildren(this.details(moment), this.actions(moment));
    }

    option(branch) {
        const selected = branch.name === store.timeline.branch;
        const text = `${branch.name} · ${count(branch.moments)}`;

        return h("option", { value: branch.tip, selected }, text);
    }

    switchTo(tip) {
        const moment = time.find(tip);

        moment && time.restore(moment);
    }

    branches() {
        const all = store.timeline.branches ?? [];

        if (all.length < 2) return null;

        const picker = h(
            "select",
            { "aria-label": "Branch", onchange: (e) => this.switchTo(e.target.value) },
            all.map((branch) => this.option(branch)),
        );

        return h("label.timeline-branch", {}, h("span", {}, "Branch"), picker);
    }

    chip(change) {
        return h("li.chip", { title: change.dataset ?? "" }, titled(change));
    }

    changes(moment) {
        const fallback = moment.parent ? "Same as before" : "First moment";
        const chips = moment.changes.length
            ? moment.changes.map((change) => this.chip(change))
            : h("li.chip", {}, fallback);

        return h("ul.timeline-changes", { "aria-label": "What changed" }, chips);
    }

    shape(data) {
        const size = `${count(data.rows)} × ${data.columns}`;

        return h("li", {}, h("span", {}, data.name), h("span", {}, size));
    }

    shapes(moment) {
        return h(
            "ul.timeline-data",
            {},
            moment.data.map((data) => this.shape(data)),
        );
    }

    verdict(moment) {
        const travel = store.travel?.moment === moment.id ? store.travel : null;

        if (!travel) return null;

        const [tone, text] = VERDICTS[Boolean(travel.exact)];
        const className = `timeline-verdict ${tone}`;

        return h("p.timeline-verdict", { role: "status", className }, text);
    }

    details(moment) {
        const head = h(
            "div.timeline-head",
            {},
            h("strong", {}, time.label(moment)),
            moment.head && h("span.badge", {}, "now"),
            h("span.timeline-when", {}, `${when(moment.at)} · ${moment.branch}`),
        );

        const parts = [head, this.changes(moment), this.shapes(moment), this.verdict(moment)];

        return h("div.timeline-moment", {}, parts);
    }

    actions(moment) {
        const guest = store.live.mode === "guest";

        const restore = button("Restore", "reset", {
            title: "Put the whole project back as it was at this moment",
            disabled: guest || moment.head,
            run: () => time.restore(moment),
        });
        const compare = button("Compare with now", "swap", {
            title: "Compare this moment with now",
            disabled: moment.head,
            run: () => time.compare(moment, time.head),
        });
        const name = button("Checkpoint", "plus", { run: () => this.checkpoint() });
        const branch = button("Branch from here", "branch", {
            title: "Restore this moment and start a branch",
            run: () => this.branch(),
        });

        return h(
            "div.timeline-actions",
            {},
            restore,
            compare,
            !guest && h("div.timeline-form", {}, this.name, name),
            !guest && h("div.timeline-form", {}, this.branchName, branch),
        );
    }

    stored() {
        const stored = store.timeline.stored;

        if (!stored) return null;

        const parts = [
            `${count(time.moments.length)} moments`,
            `${count(stored.objects)} stored objects`,
            bytes(stored.bytes),
        ];

        return h("p.timeline-stored", {}, parts.join(" · "));
    }

    render() {
        const line = time.line;

        this.recording.checked = time.recording;

        if (time.guest) return this.fill(h("p.empty", {}, "The timeline of the host is not shared."));
        if (!store.timeline) return this.fill(h("p.empty", {}, EMPTY));
        if (!line.length) return this.fill(h("p.empty", {}, EMPTY), this.storage);

        const moment = this.picked;
        const at = Math.max(0, line.indexOf(moment));

        this.detail.replaceChildren(this.details(moment), this.actions(moment));
        this.fill(this.branches(), this.chart(line, at), this.detail, this.stored(), this.storage);
    }
}
