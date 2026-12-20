import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { journal } from "./journal.js";
import { tabs } from "./tabs.js";

const SHARED = ["active", "mode", "chart"];
const DELAY = 150;
const RETRY = 2000;

export const ROLES = [
    ["viewer", "Read-only"],
    ["editor", "Can edit"],
];

export const role = (id) => ROLES.find(([value]) => value === id)?.[1] ?? id;

const pause = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

class Live {
    #actions = null;
    #session = 0;
    #since = 0;
    #seen = { view: 0, data: 0 };
    #view = null;
    #sent = "";
    #applying = false;
    #timer = 0;

    async start(actions) {
        this.#actions = actions;
        SHARED.forEach((key) => store.on(key, () => this.schedule()));
        this.adopt(await call("live.status"));
    }

    get mode() {
        return store.live.mode;
    }

    get editing() {
        return this.mode === "host" || (this.mode === "guest" && store.live.role === "editor");
    }

    adopt(status) {
        store.set({
            live: { participants: [], ...status, follow: store.live.follow },
        });
    }

    key() {
        return JSON.stringify({ active: store.active, mode: store.mode, chart: store.chart });
    }

    async host(name, roleId, scope) {
        this.adopt(await call("live.host", { name, role: roleId, scope }));
        this.begin();
        this.publish();
    }

    async join(code, name) {
        this.adopt(await call("live.join", { code, name }));
        tabs.reset();
        store.set({ project: null });
        await this.#actions.refresh();
        await this.#actions.activate(null);
        this.begin();
    }

    async stop() {
        const guest = this.mode === "guest";
        this.#session++;
        this.adopt(await call("live.stop"));
        guest ? await this.home() : toasts.show("Hosting stopped");
    }

    async home() {
        tabs.reset();
        await this.#actions.refresh();
        await this.#actions.activate(store.datasets.at(-1)?.id ?? null);
    }

    begin() {
        this.#since = 0;
        this.#seen = { view: 0, data: 0 };
        this.#view = null;
        this.#sent = "";
        this.loop(++this.#session);
    }

    async loop(session) {
        while (session === this.#session) {
            let snapshot = null;
            try {
                snapshot = await call("live.poll", { since: this.#since });
            } catch (error) {
                if (session !== this.#session) return;
                toasts.error(error);
                await pause(RETRY);
                continue;
            }
            if (session !== this.#session) return;
            if (snapshot.ended) return this.ended(snapshot.reason);
            await this.apply(snapshot).catch((error) => toasts.error(error));
        }
    }

    async ended(reason) {
        this.#session++;
        const guest = this.mode === "guest";
        this.adopt(await call("live.status"));
        if (!guest) return;
        toasts.show(`You left ${store.live.host ?? "the"} session · ${reason}`, "error");
        await this.home();
    }

    async apply(snapshot) {
        this.#since = snapshot.seq;
        const me = store.live.me;
        const self = snapshot.participants.find((p) => p.id === me);
        store.set({
            live: {
                ...store.live,
                participants: snapshot.participants,
                role: this.mode === "guest" ? (self?.role ?? store.live.role) : store.live.role,
            },
        });
        const { data, view } = snapshot;
        if (data.seq > this.#seen.data) {
            this.#seen.data = data.seq;
            data.by === me || (await this.#actions.reload());
        }
        if (view.seq > this.#seen.view) {
            this.#seen.view = view.seq;
            if (view.by !== me && view.value) {
                this.#view = view.value;
                store.live.follow && (await this.follow(view.value));
            }
        }
    }

    async follow(view) {
        this.#applying = true;
        try {
            const known = store.datasets.some((d) => d.id === view.active);
            view.active === store.active || (await this.#actions.activate(known ? view.active : null));
            view.chart?.family && store.set({ chart: structuredClone(view.chart) });
            view.mode && store.active !== null && store.set({ mode: view.mode });
            this.#sent = this.key();
            journal.adopt();
        } finally {
            this.#applying = false;
        }
    }

    schedule() {
        if (this.mode === "off" || this.#applying || !this.editing) return;
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.publish(), DELAY);
    }

    publish() {
        if (this.mode === "off" || this.#applying || !this.editing) return;
        const key = this.key();
        if (key === this.#sent) return;
        this.#sent = key;
        call("live.publish", { view: JSON.parse(key) }).catch((error) => toasts.error(error));
    }

    async toggle() {
        const follow = !store.live.follow;
        store.set({ live: { ...store.live, follow } });
        follow && this.#view && (await this.follow(this.#view));
    }

    async assign(id, roleId) {
        this.adopt(await call("live.role", { id, role: roleId }));
    }

    async kick(id) {
        this.adopt(await call("live.kick", { id }));
    }

    async copy() {
        await navigator.clipboard.writeText(store.live.code);
        toasts.show("Join code copied");
    }
}

export const live = new Live();
