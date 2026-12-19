import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { finder } from "./find.js";
import { Command, commands } from "./registry.js";

const hasData = () => store.active !== null;

export function registerCommands(palette) {
    [
        new Command("file.open", () => actions.open()),
        new Command(
            "file.export",
            () => actions.export(),
            () => hasData() && Boolean(store.rendered),
        ),
        new Command("data.paste", () => actions.pasteClipboard()),
        new Command("data.find", () => finder.open(), hasData),
        new Command("data.preview", () => store.set({ mode: "table" }), hasData),
        new Command("data.stats", () => store.set({ mode: "table" }), hasData),
        new Command(
            "data.cache",
            () => actions.cache(),
            () => Boolean(store.usage),
        ),
        new Command("chart.new", () => store.set({ mode: "chart" }), hasData),
        new Command("chart.suggest", () => store.set({ mode: "chart" }), hasData),
        new Command("view.palette", () => palette.open()),
        new Command("view.theme", () => actions.theme()),
        new Command("view.layout", () => actions.resetLayout()),
    ].forEach((command) => commands.register(command));
}
