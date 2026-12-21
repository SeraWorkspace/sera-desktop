import { call } from "../core/ipc.js";

const BUGS = ["TypeError", "ReferenceError", "RangeError", "SyntaxError"];
const LIMIT = 5;

class CrashReports {
    #seen = new Set();

    watch() {
        window.addEventListener("error", (event) => this.capture(event.error ?? event.message, event.filename));
        window.addEventListener("unhandledrejection", (event) => this.capture(event.reason));
    }

    capture(error, where = "") {
        const bug = error instanceof Error ? BUGS.includes(error.name) : typeof error === "string" && Boolean(where);
        const message = String(error?.message ?? error);
        if (!bug || this.#seen.has(message) || this.#seen.size >= LIMIT) return;
        this.#seen.add(message);
        const location =
            where ||
            String(error?.stack ?? "")
                .split("\n")[1]
                ?.trim() ||
            "";
        call("crashes.record", { kind: "ui", message, location, trace: String(error?.stack ?? "") }).catch(() => {});
    }

    async pending() {
        const listed = await call("crashes.list");
        return listed.ask && listed.reports.length > 0;
    }
}

export const crashes = new CrashReports();
