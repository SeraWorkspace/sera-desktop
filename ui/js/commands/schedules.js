import { call, listen } from "../core/ipc.js";
import { toasts } from "../views/toast.js";

export const EVENT = "schedules";
export const NOTICE = "schedules:notice";

const HOUR = 3_600_000;

const offset = () => -new Date().getTimezoneOffset();

class Schedules {
    #options = null;

    async options() {
        this.#options ??= await call("schedules.options");

        return this.#options;
    }

    list() {
        return call("schedules.list");
    }

    preview(cadence, params) {
        return call("schedules.preview", { cadence, params, offset: offset() });
    }

    save(job, cadence, params) {
        return call("schedules.save", {
            job: { ...job, offset: offset() },
            cadence,
            params,
        });
    }

    remove(id) {
        return call("schedules.remove", { id });
    }

    run(id) {
        return call("schedules.run", { id });
    }

    follow(handler) {
        return listen(EVENT, handler);
    }

    async clock() {
        return call("schedules.clock", { offset: offset() });
    }

    watch() {
        const failed = (error) => toasts.error(error);
        const adjust = () => this.clock().catch(failed);

        listen(NOTICE, ([title, body]) => this.notify(title, body)).catch(failed);
        adjust();
        setInterval(adjust, HOUR);
    }

    notify(title, body) {
        toasts.show(`${title} · ${body}`);

        if (!("Notification" in window)) return;

        const show = () => new Notification(title, { body });

        if (Notification.permission === "granted") return show();

        Notification.requestPermission()
            .then((answer) => answer === "granted" && show())
            .catch((error) => toasts.error(error));
    }
}

export const schedules = new Schedules();
