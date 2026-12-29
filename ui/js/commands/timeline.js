import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { board } from "./board.js";
import { space } from "./canvas.js";
import { history } from "./history.js";
import { project } from "./project.js";
import { tabs } from "./tabs.js";

const VERDICTS = {
    true: ["Restored {label} exactly", "info"],
    false: ["Restored {label}, but the data differs from what was recorded", "error"],
};

const fill = (text, values) => text.replace(/\{(\w+)\}/g, (_, key) => values[key]);

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));

export const snapshot = () => ({
    active: store.active,
    chart: store.chart,
    project: store.project?.path ?? null,
    themes: store.themes,
    board: board.saved(),
    filters: store.boardFilter,
    canvas: space.saved(),
    ...tabs.saved(),
});

class TimeMachine {
    #dialog = null;
    #actions = null;
    #queue = Promise.resolve();
    #refused = "";
    #guest = false;

    start(actions, dialog) {
        this.#actions = actions;
        this.#dialog = dialog;

        store.on("project", () => this.load());
        store.on("live", () => this.guest === this.#guest || this.load());

        return this.load();
    }

    get guest() {
        return store.live.mode === "guest";
    }

    get recording() {
        return store.timeline?.recording !== false;
    }

    get args() {
        return { project: store.project?.path ?? null };
    }

    get moments() {
        return store.timeline?.moments ?? [];
    }

    get line() {
        const ids = store.timeline?.line ?? [];

        return ids.map((id) => this.find(id)).filter(Boolean);
    }

    get head() {
        return this.moments.find((moment) => moment.head) ?? null;
    }

    find(id) {
        return this.moments.find((moment) => moment.id === id) ?? null;
    }

    label(moment) {
        const current = this.find(moment.id) ?? moment;
        const number = this.moments.indexOf(current) + 1;

        return current.name || `moment ${number}`;
    }

    record(state = snapshot(), asked = true) {
        if (this.guest) return Promise.resolve(null);

        this.#queue = this.#queue.then(() => this.#record({ ...state, asked }));

        return this.#queue;
    }

    async #record(state) {
        const args = { ...state, ...this.args };
        const done = await call("timeline.record", args).catch((error) => this.refuse(error));

        done && (this.#refused = "");
        done?.recorded && (await this.load());

        return done;
    }

    refuse(error) {
        const message = String(error?.message ?? error);

        message === this.#refused || toasts.show(`Time machine: ${message}`, "error");
        this.#refused = message;

        return null;
    }

    async load() {
        this.#guest = this.guest;

        if (this.#guest) return store.set({ timeline: null });

        const listed = await call("timeline.list", this.args).catch((error) => this.refuse(error));

        store.set({ timeline: listed });

        return listed;
    }

    async keep(on) {
        await call("timeline.recording", { on });
        await this.load();

        toasts.show(on ? "Changes are recorded again" : "Changes are no longer recorded");
    }

    async erase(every) {
        const { kept } = await call("timeline.erase", { ...this.args, every });

        store.set({ travel: null, scrub: null });
        await this.load();

        toasts.show(kept ? `Timeline erased · copies kept for open datasets: ${kept}` : "Timeline erased");
    }

    async travel(endpoint, moment, extra = {}) {
        await this.record();

        const previous = store.datasets.map((dataset) => dataset.id);
        const args = { ...this.args, ...extra, moment: moment.id };
        const opened = await call(endpoint, args);

        previous.forEach((id) => history.forget(id));
        await project.settle(opened, this.#actions, false, true);

        store.set({
            travel: { moment: moment.id, exact: opened.exact },
            scrub: moment.id,
        });
        await this.load();

        return opened;
    }

    async restore(moment) {
        const opened = await this.travel("timeline.restore", moment);
        const [text, tone] = VERDICTS[Boolean(opened.exact)];

        toasts.show(fill(text, { label: this.label(moment) }), tone);
    }

    async branch(moment, name) {
        const opened = await this.travel("timeline.branch", moment, { name });

        toasts.show(`Branch ${opened.branch} starts at ${this.label(moment)}`);
    }

    fallback(target) {
        const named = this.moments.filter((moment) => moment.name).length;

        return target.name || `checkpoint ${named + 1}`;
    }

    async checkpoint(name, moment = null) {
        moment || (await this.record());

        const target = moment ?? this.head;

        if (!target) return toasts.show("Nothing is recorded yet", "error");

        const args = {
            ...this.args,
            moment: target.id,
            name: name.trim() || this.fallback(target),
        };
        const saved = await call("timeline.checkpoint", args);

        store.set({ timeline: { ...store.timeline, ...saved } });
        toasts.show(`Saved the checkpoint ${saved.name}`);
    }

    async compare(before = null, after = null) {
        await this.record();

        const line = this.line;
        const from = before ?? line.at(-2) ?? line[0];
        const to = after ?? this.head ?? line.at(-1);

        if (!from || !to) return toasts.show("The timeline needs two moments to compare");

        return this.#dialog.open(from, to);
    }

    side(moment, index) {
        const name = moment.data[index]?.name;

        return {
            ...this.args,
            moment: moment.id,
            index,
            label: `${name} · ${this.label(moment)}`,
        };
    }

    diff(before, after, index) {
        const sides = [before, after].map((moment) => this.side(moment, index));

        return this.#actions.diff.open(...sides);
    }

    step(by) {
        const line = this.line;
        const picked = line.findIndex((moment) => moment.id === (store.scrub ?? this.head?.id));
        const from = picked === -1 ? line.length - 1 : picked;
        const next = line[clamp(from + by, 0, line.length - 1)];

        next && store.set({ scrub: next.id });

        return next;
    }
}

export const time = new TimeMachine();
