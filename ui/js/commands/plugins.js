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

    run(command) {
        actions.reveal("scripts");
        return scripts.append({ name: command.title, code: command.code });
    }
}

export const plugins = new PluginActions();
