import { dialog } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { schedules } from "../commands/schedules.js";
import { wardrobe } from "../engine/appearance.js";
import { engine } from "../engine/engine.js";
import { toasts } from "./toast.js";

const SHOWN = 30;
const HEIGHT = 170;
const WEEKDAYS = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const QUIET = [{ name: "no_title", args: {} }];

const FRAME_STYLE = [
    "<style>",
    "html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}",
    "</style>",
].join("");

const FILES = new Map([
    ["project", [{ name: "Sera project", extensions: ["sera", "json"] }]],
    ["pipeline", [{ name: "Sera project", extensions: ["sera", "json"] }]],
    ["notebook", [{ name: "Notebook", extensions: ["ipynb"] }]],
    ["report", [{ name: "Notebook", extensions: ["ipynb"] }]],
]);

const STATUS = new Map([
    ["ok", ["check", "Succeeded"]],
    ["failed", ["alert", "Failed"]],
    ["skipped", ["history", "Skipped"]],
]);

const TRIGGERS = new Map([
    ["schedule", "On schedule"],
    ["catch-up", "Caught up at start"],
    ["manual", "Run now"],
    ["cli", "Command line"],
]);

const when = (ms) => (ms ? new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" }) : "—");

const millis = (value) => (value >= 1000 ? `${(value / 1000).toFixed(2)} s` : `${value.toFixed(0)} ms`);

const option = (value, text, picked) => h("option", { value, selected: String(value) === String(picked) }, text);

const blank = () => ({
    id: "",
    name: "",
    target: { kind: "project", path: "", export: "" },
    cron: "0 7 * * *",
    catch_up: true,
    enabled: true,
    notices: [{ kind: "desktop", failures: false }],
    created: 0,
});

class Field {
    constructor(id, label, build) {
        this.id = id;
        this.label = label;
        this.build = build;
    }

    input(value) {
        return this.build(value);
    }
}

const fields = new Registry();

fields.register(
    new Field("time", "At", (value = "07:00") => h("input", { type: "time", value, "aria-label": "Time" })),
);

fields.register(
    new Field("minute", "Minute past the hour", (value = 0) =>
        h("input", { type: "number", min: 0, max: 59, value, "aria-label": "Minute" }),
    ),
);

fields.register(
    new Field("weekday", "On", (value = 1) =>
        h(
            "select",
            { "aria-label": "Weekday" },
            WEEKDAYS.map((day, at) => option(at, day, value)),
        ),
    ),
);

fields.register(
    new Field("day", "Day of the month", (value = 1) =>
        h("input", { type: "number", min: 1, max: 28, value, "aria-label": "Day of the month" }),
    ),
);

fields.register(
    new Field("cron", "Cron line", (value = "0 7 * * *") =>
        h("input.schedule-cron", {
            value,
            spellcheck: false,
            "aria-label": "Cron line",
            placeholder: "minute hour day month weekday",
        }),
    ),
);

function guess(cron) {
    const [minute, hour, day, month, weekday] = cron.split(" ");
    const time = `${hour.padStart(2, "0")}:${minute.padStart(2, "0")}`;
    const plain = /^\d+$/;

    if (!plain.test(minute)) return ["custom", { cron }];
    if (hour === "*" && day === "*" && month === "*" && weekday === "*") return ["hourly", { minute }];
    if (!plain.test(hour) || month !== "*") return ["custom", { cron }];
    if (day === "*" && weekday === "*") return ["daily", { time }];
    if (day === "*" && weekday === "1-5") return ["weekdays", { time }];
    if (day === "*" && plain.test(weekday)) return ["weekly", { time, weekday }];
    if (plain.test(day) && weekday === "*") return ["monthly", { time, day }];

    return ["custom", { cron }];
}

class History {
    #painted = "";

    constructor() {
        this.chart = h("div.schedule-chart");
        this.rows = h("tbody");
        this.log = h("pre.schedule-log", { tabindex: "0", "aria-label": "Run log" });
        this.root = h(
            "div.schedule-history",
            {},
            this.chart,
            h(
                "div.schedule-table",
                {},
                h(
                    "table",
                    {},
                    h(
                        "thead",
                        {},
                        h(
                            "tr",
                            {},
                            ["", "Started", "Trigger", "Duration", "Rows", "Fingerprint"].map((t) => h("th", {}, t)),
                        ),
                    ),
                    this.rows,
                ),
            ),
            this.log,
        );
    }

    show(runs) {
        const latest = [...runs].reverse();

        this.rows.replaceChildren(...latest.map((run) => this.row(run)));
        this.pick(latest[0]);
        this.draw(runs.slice(-SHOWN));
    }

    row(run) {
        const [mark, label] = STATUS.get(run.status) ?? STATUS.get("ok");

        return h(
            "tr",
            {
                tabindex: "0",
                dataset: { status: run.status },
                onclick: () => this.pick(run),
                onkeydown: (e) => e.key === "Enter" && this.pick(run),
            },
            h("td", { title: label, "aria-label": label }, icon(mark)),
            h("td", {}, when(run.started)),
            h("td", {}, TRIGGERS.get(run.trigger) ?? run.trigger),
            h("td.number", {}, millis(run.elapsed)),
            h("td.number", {}, count(run.rows)),
            h("td.mono", { title: run.fingerprint }, run.fingerprint.slice(0, 12)),
        );
    }

    pick(run) {
        const lines = run ? [...run.outputs.map((o) => `wrote ${o}`), ...run.log] : [];

        this.log.textContent = run ? lines.join("\n") || "Nothing to report." : "No run yet.";
    }

    styled(page) {
        const calls = [...wardrobe.ambience(store.brand?.values ?? {}, false, "2d"), ...QUIET];

        return calls.reduce((drawn, call) => engine.apply(drawn, call.name, call.args), page);
    }

    async draw(runs) {
        const width = Math.round(this.chart.clientWidth || 0);
        const timed = runs.filter((run) => run.status !== "skipped");

        if (!width || timed.length < 1 || store.engine !== "ready") {
            this.#painted = "";
            this.chart.replaceChildren(h("p.schedule-empty", {}, "Durations appear after the first run."));
            return;
        }

        const kwargs = {
            labels: timed.map((run) =>
                new Date(run.started).toLocaleString(undefined, { dateStyle: "short", timeStyle: "short" }),
            ),
            values: timed.map((run) => Number(run.elapsed.toFixed(1))),
            width,
            height: HEIGHT,
        };

        const signature = JSON.stringify([kwargs, store.brand]);

        if (signature === this.#painted) return;

        this.#painted = signature;

        try {
            const page = await engine.render("bar", kwargs);
            const frame = h("iframe.schedule-frame", { title: "Run durations (ms)", sandbox: "allow-scripts" });

            if (signature !== this.#painted) return;

            frame.srcdoc = FRAME_STYLE + this.styled(page);
            this.chart.replaceChildren(frame);
        } catch (error) {
            const cause = `The durations could not be drawn: ${error?.message ?? error}`;

            this.#painted = "";
            this.chart.replaceChildren(h("p.schedule-empty", { role: "alert" }, cause));
        }
    }
}

export class ScheduleDialog {
    #jobs = [];
    #runs = [];
    #job = blank();
    #cadence = "daily";
    #inputs = new Map();
    #timer = 0;
    #path = "";

    constructor(root) {
        this.root = root;
        this.list = h("ul.schedule-list", { role: "listbox", "aria-label": "Schedules" });
        this.name = h("input", { "aria-label": "Name", placeholder: "Morning sales refresh" });
        this.kind = h("select", { "aria-label": "What to run", onchange: () => this.picked() });
        this.path = h("input.schedule-path", { "aria-label": "File", readOnly: true, placeholder: "Choose a file…" });
        this.export = h("input", { "aria-label": "Also save the result as", placeholder: "Optional: out/sales.csv" });
        this.limit = h("input", { type: "number", min: 1, step: "any", "aria-label": "Stop after (minutes)" });
        this.limited = h(
            "label.schedule-row",
            {},
            h("span", {}, "Stop after"),
            this.limit,
            h("span.schedule-unit", {}, "minutes"),
        );
        this.cadence = h("select", { "aria-label": "Repeat", onchange: () => this.repeat({}) });
        this.when = h("div.schedule-when");
        this.words = h("p.schedule-words", { role: "status" });
        this.upcoming = h("ol.schedule-upcoming");
        this.catchUp = h("input", { type: "checkbox" });
        this.enabled = h("input", { type: "checkbox" });
        this.desktop = h("input", { type: "checkbox" });
        this.webhook = h("input", { type: "url", placeholder: "https://hooks.example.com/…", "aria-label": "Webhook" });
        this.failures = h("input", { type: "checkbox" });
        this.history = new History();
        this.facts = h("dl.schedule-facts");
        this.remove = h("button.tool", { type: "button", onclick: () => this.drop() }, "Delete");
        this.runNow = h("button.tool", { type: "button", onclick: () => this.now() }, icon("play"), "Run now");

        this.dialog = h(
            "div.dialog.schedules",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Scheduled runs",
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Scheduled runs"),
            h(
                "div.schedule-body",
                {},
                h(
                    "aside.schedule-side",
                    {},
                    this.list,
                    h(
                        "button.tool",
                        { type: "button", onclick: () => this.edit(blank()) },
                        icon("plus"),
                        "New schedule",
                    ),
                ),
                h("section.schedule-main", {}, this.form(), this.facts, this.history.root),
            ),
            h(
                "div.dialog-actions",
                {},
                this.remove,
                this.runNow,
                h("button.tool", { type: "button", onclick: () => this.close() }, "Close"),
                h("button.tool.primary", { type: "button", onclick: () => this.save() }, "Save"),
            ),
        );

        this.root.append(this.dialog);
        schedules.follow(() => this.root.hidden || this.load()).catch((error) => toasts.error(error));
    }

    form() {
        const row = (label, ...inputs) => h("label.schedule-row", {}, h("span", {}, label), ...inputs);

        return h(
            "div.schedule-form",
            {},
            row("Name", this.name),
            row("Run", this.kind),
            row(
                "File",
                this.path,
                h("button.tool", { type: "button", onclick: () => this.browse() }, icon("folder"), "Browse…"),
            ),
            row("Save result as", this.export),
            this.limited,
            row("Repeat", this.cadence),
            this.when,
            h("div.schedule-preview", {}, this.words, this.upcoming),
            h(
                "div.schedule-checks",
                {},
                h("label", {}, this.catchUp, "Run missed schedules when Sera Desktop starts"),
                h("label", {}, this.enabled, "On"),
            ),
            h(
                "fieldset.schedule-notices",
                {},
                h("legend", {}, "Notify"),
                h("label", {}, this.desktop, "Desktop notification"),
                row("Webhook", this.webhook),
                h("label", {}, this.failures, "Only when a run fails"),
            ),
        );
    }

    async open() {
        const { kinds, cadences, limit, longest } = await schedules.options();

        this.kinds = new Map(kinds.map((k) => [k.id, k]));
        this.limit.placeholder = String(limit);
        this.limit.max = longest;

        this.kind.replaceChildren(...kinds.map((k) => option(k.id, k.title, this.#job.target.kind)));
        this.cadence.replaceChildren(...cadences.map((c) => option(c.id, c.title, this.#cadence)));
        this.cadences = new Map(cadences.map((c) => [c.id, c]));
        this.root.hidden = false;

        await this.load();
        this.name.focus();
    }

    close() {
        this.root.hidden = true;
    }

    async load() {
        try {
            const { jobs, runs } = await schedules.list();

            this.#jobs = jobs;
            this.#runs = runs;
        } catch (error) {
            return toasts.error(error);
        }

        const current = this.#jobs.find((shown) => shown.job.id === this.#job.id);

        this.edit(current?.job ?? (this.#job.id ? this.#jobs[0]?.job : this.#job) ?? blank(), false);
    }

    paintList() {
        this.list.replaceChildren(
            ...this.#jobs.map(({ job, words, next, last }) =>
                h(
                    "li.schedule-item",
                    {
                        role: "option",
                        tabindex: "0",
                        "aria-selected": String(job.id === this.#job.id),
                        dataset: { status: last?.status ?? "", off: String(!job.enabled) },
                        onclick: () => this.edit(job),
                        onkeydown: (e) => e.key === "Enter" && this.edit(job),
                    },
                    h("strong", {}, job.name),
                    h("span", {}, words),
                    h("span", {}, job.enabled ? `Next ${when(next)}` : "Off"),
                ),
            ),
        );
    }

    edit(job, focus = true) {
        this.#job = structuredClone(job);

        const [cadence, params] = guess(job.cron);
        const webhook = job.notices.find((n) => n.kind === "webhook");

        this.name.value = job.name;
        this.kind.value = job.target.kind;
        this.choose(job.target.path);
        this.export.value = job.target.export ?? "";
        this.limit.value = job.target.limit ?? "";
        this.bound();
        this.catchUp.checked = job.catch_up;
        this.enabled.checked = job.enabled;
        this.desktop.checked = job.notices.some((n) => n.kind === "desktop");
        this.webhook.value = webhook?.address ?? "";
        this.failures.checked = job.notices.some((n) => n.failures);
        this.cadence.value = cadence;
        this.remove.disabled = this.runNow.disabled = !job.id;

        this.repeat(params);
        this.paintList();
        this.paintRuns();
        focus && this.name.focus();
    }

    paintRuns() {
        const runs = this.#runs.filter((run) => run.job === this.#job.id).reverse();
        const shown = this.#jobs.find((s) => s.job.id === this.#job.id);
        const ok = runs.filter((run) => run.status === "ok").length;

        const facts = [
            ["Runs", count(runs.length)],
            ["Succeeded", runs.length ? `${Math.round((ok / runs.length) * 100)} %` : "—"],
            ["Last run", when(shown?.last?.started)],
            ["Next run", shown?.job.enabled ? when(shown?.next) : "Off"],
        ];

        this.facts.replaceChildren(...facts.flatMap(([term, value]) => [h("dt", {}, term), h("dd", {}, value)]));
        this.history.show(runs);
    }

    choose(path) {
        const parts = path.split(/[\\/]/).filter(Boolean);

        this.#path = path;
        this.path.value = parts.length > 2 ? `…/${parts.slice(-2).join("/")}` : path;
        this.path.title = path;
    }

    picked() {
        this.#job.target.kind = this.kind.value;
        this.bound();
    }

    bound() {
        this.limited.hidden = !this.kinds?.get(this.kind.value)?.limited;
    }

    async browse() {
        const filters = FILES.get(this.kind.value);
        const path = await dialog().open({ multiple: false, directory: false, filters });

        if (path) this.choose(path);
    }

    repeat(params) {
        const cadence = this.cadences?.get(this.cadence.value);

        this.#cadence = this.cadence.value;
        this.#inputs = new Map(
            (cadence?.fields ?? []).map((id) => {
                const input = fields.get(id).input(params[id]);

                input.addEventListener("input", () => this.preview());
                return [id, input];
            }),
        );

        this.when.replaceChildren(
            ...[...this.#inputs].map(([id, input]) =>
                h("label.schedule-row", {}, h("span", {}, fields.get(id).label), input),
            ),
        );
        this.preview();
    }

    params() {
        return Object.fromEntries([...this.#inputs].map(([id, input]) => [id, input.value]));
    }

    preview() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(async () => {
            try {
                const shown = await schedules.preview(this.#cadence, this.params());

                this.words.textContent = shown.words;
                this.upcoming.replaceChildren(...shown.upcoming.map((at) => h("li", {}, when(at))));
                this.words.dataset.wrong = "false";
            } catch (error) {
                this.words.textContent = String(error);
                this.words.dataset.wrong = "true";
                this.upcoming.replaceChildren();
            }
        }, 120);
    }

    collected() {
        const notices = [
            this.desktop.checked && { kind: "desktop", failures: this.failures.checked },
            this.webhook.value.trim() && {
                kind: "webhook",
                address: this.webhook.value.trim(),
                failures: this.failures.checked,
            },
        ].filter(Boolean);

        return {
            ...this.#job,
            name: this.name.value.trim(),
            target: {
                ...this.#job.target,
                kind: this.kind.value,
                path: this.#path,
                export: this.export.value.trim() || null,
                limit: this.limited.hidden || !this.limit.value ? null : Number(this.limit.value),
            },
            catch_up: this.catchUp.checked,
            enabled: this.enabled.checked,
            notices,
        };
    }

    async save() {
        try {
            const saved = await schedules.save(this.collected(), this.#cadence, this.params());

            this.#job = saved.job;
            toasts.show(`${saved.job.name}: ${saved.words}`);
            await this.load();
        } catch (error) {
            toasts.error(error);
        }
    }

    async now() {
        this.runNow.disabled = true;

        try {
            const run = await schedules.run(this.#job.id);

            run.status === "failed" ? toasts.error(run.log.at(-1) ?? "The run failed") : toasts.show(`${run.name} ran`);
        } catch (error) {
            toasts.error(error);
        }

        this.runNow.disabled = false;
        await this.load();
    }

    async drop() {
        await schedules.remove(this.#job.id).catch((error) => toasts.error(error));
        this.#job = blank();
        await this.load();
    }
}
