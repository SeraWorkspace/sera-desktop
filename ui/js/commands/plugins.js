import { call, listen } from "../core/ipc.js";
import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { Command, commands } from "./registry.js";
import { contributions } from "./points.js";
import { scripts } from "./scripts.js";
import { toasts } from "../views/toast.js";

const PREFIX = "plugin.";
const EVENT = "plugins";
const RELOADED = "plugins-reloaded";

class PluginActions {
    #signatures = new Map();

    async start() {
        await this.refresh();
        listen(EVENT, () => this.refresh());
        listen(RELOADED, (reloaded) => this.reloaded(reloaded));
    }

    reloaded(reloaded) {
        reloaded.forEach(({ id, error }) =>
            error
                ? toasts.error(`${id} did not reload: ${error}`)
                : toasts.show(`Reloaded ${id ?? "the plugins folder"}`),
        );
    }

    async refresh() {
        const listed = await call("plugins.list");
        store.set({ plugins: listed });
        if (this.sync(listed)) commands.describe(await call("app.commands"));
        return listed;
    }

    sync(listed) {
        const wanted = new Map(
            [
                ...listed.plugins
                    .filter((plugin) => plugin.loaded)
                    .flatMap((plugin) => plugin.commands)
                    .map((command) => ({
                        id: command.id,
                        source: command,
                        run: () => this.run(command),
                        enabled: () => store.active !== null && scripts.editable,
                    })),
                ...contributions(listed),
            ].map((command) => [command.id, { ...command, signature: JSON.stringify(command.source) }]),
        );
        const stale = commands
            .all()
            .filter(
                (command) =>
                    command.id.startsWith(PREFIX) &&
                    wanted.get(command.id)?.signature !== this.#signatures.get(command.id),
            );
        stale.forEach((command) => (commands.unregister(command.id), this.#signatures.delete(command.id)));
        const fresh = [...wanted.values()].filter((command) => !commands.has(command.id));
        fresh.forEach((command) => {
            commands.register(new Command(command.id, command.run, command.enabled));
            this.#signatures.set(command.id, command.signature);
        });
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

    develop(on) {
        return this.change("plugins.develop", { on });
    }

    forget(id) {
        return this.change("plugins.forget", { id });
    }

    catalog(fresh) {
        return call("plugins.catalog", { fresh });
    }

    get(id) {
        return this.change("plugins.get", { id });
    }

    point(address) {
        return call("plugins.point", { address });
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
