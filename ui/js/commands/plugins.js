import { call, listen } from "../core/ipc.js";
import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { Command, commands } from "./registry.js";
import { scripts } from "./scripts.js";

const PREFIX = "plugin.";
const EVENT = "plugins";

class PluginActions {
    async start() {
        await this.refresh();
        listen(EVENT, () => this.refresh());
    }

    async refresh() {
        const listed = await call("plugins.list");
        store.set({ plugins: listed });
        if (this.sync(listed)) commands.describe(await call("app.commands"));
        return listed;
    }

    sync(listed) {
        const wanted = new Map(
            listed.plugins
                .filter((plugin) => plugin.loaded)
                .flatMap((plugin) => plugin.commands)
                .map((command) => [command.id, command]),
        );
        const stale = commands.all().filter((command) => command.id.startsWith(PREFIX) && !wanted.has(command.id));
        const fresh = [...wanted.values()].filter((command) => !commands.has(command.id));
        stale.forEach((command) => commands.unregister(command.id));
        fresh.forEach((command) =>
            commands.register(
                new Command(
                    command.id,
                    () => this.run(command),
                    () => store.active !== null && scripts.editable,
                ),
            ),
        );
        return stale.length + fresh.length > 0;
    }

    async change(endpoint, args) {
        const result = await call(endpoint, args);
        await this.refresh();
        return result;
    }

    configure(id, values) {
        return this.change("plugins.configure", { id, values });
    }

    grant(id, capability, granted) {
        return this.change("plugins.grant", { id, capability, granted });
    }

    install(from) {
        return this.change("plugins.install", { from });
    }

    update(id) {
        return this.change("plugins.update", { id });
    }

    uninstall(id) {
        return this.change("plugins.uninstall", { id });
    }

    enable(id, enabled) {
        return this.change("plugins.enable", { id, enabled });
    }

    reload() {
        return this.change("plugins.reload", {});
    }

    safe(on) {
        return this.change("plugins.safe", { on });
    }

    forget(id) {
        return this.change("plugins.forget", { id });
    }

    browse(id) {
        return call("plugins.browse", { id });
    }

    run(command) {
        actions.reveal("scripts");
        return scripts.append({ name: command.title, code: command.code });
    }
}

export const plugins = new PluginActions();
