import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { Command, commands } from "./registry.js";
import { scripts } from "./scripts.js";

class PluginActions {
    async start() {
        const listed = await call("plugins.list");
        store.set({ plugins: listed });
        listed.plugins
            .flatMap((plugin) => plugin.commands)
            .forEach((command) =>
                commands.register(
                    new Command(
                        command.id,
                        () => this.run(command),
                        () => store.active !== null && scripts.editable,
                    ),
                ),
            );
    }

    async refresh() {
        store.set({ plugins: await call("plugins.list") });
    }

    async configure(id, values) {
        await call("plugins.configure", { id, values });
        await this.refresh();
    }

    async grant(id, capability, granted) {
        await call("plugins.grant", { id, capability, granted });
        await this.refresh();
    }

    run(command) {
        actions.reveal("scripts");
        return scripts.append({ name: command.title, code: command.code });
    }
}

export const plugins = new PluginActions();
