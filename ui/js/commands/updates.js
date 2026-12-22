import { call } from "../core/ipc.js";
import { store } from "../core/store.js";

const DAY = 24 * 60 * 60 * 1000;
const POLL = 300;

class Updates {
    #timer = null;

    keep(status) {
        store.set({ update: status });
        status.stage === "downloading" ? this.follow() : clearTimeout(this.#timer);
        return status;
    }

    follow() {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.status(), POLL);
    }

    async status() {
        return this.keep(await call("updates.status"));
    }

    async check() {
        return this.keep(await call("updates.check"));
    }

    async download() {
        return this.keep(await call("updates.download"));
    }

    async cancel() {
        await call("updates.cancel");
        return this.status();
    }

    async choose(patch) {
        return this.keep(await call("updates.choose", patch));
    }

    page() {
        return call("updates.page");
    }

    install() {
        return call("updates.install");
    }

    async startup() {
        const status = await this.status();
        const due = Date.now() - (status.checked ?? 0) > DAY;
        return status.automatic && due ? this.check() : status;
    }
}

export const updates = new Updates();
