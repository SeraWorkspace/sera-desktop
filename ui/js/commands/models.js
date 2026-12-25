import { Bus } from "../core/bus.js";
import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { notebooks } from "./notebooks.js";

const POLL = 150;
const CANCELLED = "training was cancelled";

export const SEED = 42;
export const FOLDS = 5;

const AUTO = "auto";

const failed = (error) => String(error?.message ?? error);

class Models extends Bus {
    learners = [];
    lab = null;
    error = "";
    running = null;
    #count = 0;

    choice = {
        target: "",
        task: AUTO,
        seed: SEED,
        folds: FOLDS,
        picked: new Set(),
    };

    start() {
        store.on("active", () => this.forget());
    }

    forget() {
        this.lab = null;
        this.error = "";
        this.choice.target = "";
        this.emit("change");
    }

    async load() {
        if (this.learners.length) return this.learners;

        this.learners = await call("models.learners");
        this.choice.picked = new Set(this.learners.map((learner) => learner.id));
        this.emit("change");

        return this.learners;
    }

    set(change) {
        Object.assign(this.choice, change);
        this.emit("change");
    }

    toggle(id) {
        const picked = new Set(this.choice.picked);

        picked.has(id) ? picked.delete(id) : picked.add(id);
        this.set({ picked });
    }

    asked() {
        const { target, task, seed, folds, picked } = this.choice;

        return {
            id: store.active,
            target,
            task: task === AUTO ? null : task,
            seed: Number(seed),
            folds: Number(folds),
            learners: [...picked],
        };
    }

    progress(ticket) {
        const update = (state) => {
            if (!state || this.running?.ticket !== ticket) return;

            this.running = { ...this.running, ...state };
            this.emit("change");
        };

        return setInterval(() => call("models.progress", { ticket }).then(update), POLL);
    }

    async train() {
        if (this.running || !this.choice.target) return;

        const ticket = `model-${++this.#count}`;
        const timer = this.progress(ticket);

        this.running = { ticket, done: 0, total: 0 };
        this.lab = null;
        this.error = "";
        this.emit("change");

        try {
            this.lab = await call("models.train", { ...this.asked(), ticket });
        } catch (error) {
            this.error = failed(error).includes(CANCELLED) ? "" : failed(error);
        } finally {
            clearInterval(timer);
            this.running = null;
            this.emit("change");
        }
    }

    cancel() {
        const ticket = this.running?.ticket;

        return ticket ? call("models.cancel", { ticket }) : Promise.resolve(false);
    }

    async python(learner = this.lab?.best) {
        const lab = this.lab;

        const asked = {
            ...this.asked(),
            target: lab.target,
            task: lab.task,
            seed: lab.seed,
            folds: lab.folds,
            learner,
        };

        const prepared = await call("code.processes", { id: store.active, dialect: "pandas" });
        const { code } = await call("models.python", asked);
        const loading = prepared.code.replace(/\nprint\(df\)\s*$/, "").trim();

        return [loading, "", code].join("\n");
    }

    async notebook(learner) {
        await notebooks.insert(await this.python(learner));
    }

    async copy(learner) {
        await navigator.clipboard.writeText(await this.python(learner));
        toasts.show("Copied the Python pipeline");
    }
}

export const models = new Models();
