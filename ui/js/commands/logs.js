import { call, listen } from "../core/ipc.js";

export const EVENT = "activity";

class Logs {
    list(filter) {
        return call("logs.list", filter);
    }

    metrics(filter) {
        return call("logs.metrics", filter);
    }

    export(path, filter) {
        return call("logs.export", { ...filter, path });
    }

    clear() {
        return call("logs.clear");
    }

    level(level) {
        return call("logs.level", { level });
    }

    follow(handler) {
        return listen(EVENT, handler);
    }
}

export const logs = new Logs();
