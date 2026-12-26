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
    #refused = false;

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
        this.attempt(this.cancel());
        this.lab = null;
        this.error = "";
        this.choice.target = "";
        this.emit("change");
    }

    async load() {
        if (this.learners.length || this.#refused) return this.learners;

        this.learners = await call("models.learners").catch((error) => this.refuse(error));
        this.choice.picked = new Set(this.learners.map((learner) => learner.id));
        this.emit("change");

        return this.learners;
    }

    refuse(error) {
        this.#refused = true;
        this.error = `the models could not be listed, restart the app: ${failed(error)}`;

        return [];
    }

    attempt(work) {
        return work.catch((error) => toasts.error(error));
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

        const asked = this.asked();
        const ticket = `model-${++this.#count}`;
        const timer = this.progress(ticket);

        this.running = { ticket, done: 0, total: 0 };
        this.lab = null;
        this.error = "";
        this.emit("change");

        try {
            const lab = await call("models.train", { ...asked, ticket });

            this.lab = asked.id === store.active ? lab : null;
        } catch (error) {
            const kept = failed(error).includes(CANCELLED) || asked.id !== store.active;

            this.error = kept ? "" : failed(error);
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

    notebook(learner) {
        return this.attempt(this.python(learner).then((code) => notebooks.insert(code)));
    }

    copy(learner) {
        const copied = this.python(learner)
            .then((code) => navigator.clipboard.writeText(code))
            .then(() => toasts.show("Copied the Python pipeline"));

        return this.attempt(copied);
    }
}

export const models = new Models();
