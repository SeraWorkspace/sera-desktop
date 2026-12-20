import { store } from "../core/store.js";
import { actions } from "./actions.js";
import { finder } from "./find.js";
import { processes } from "./processes.js";
import { project } from "./project.js";
import { Command, commands } from "./registry.js";
import { tabs } from "./tabs.js";

const hasData = () => store.active !== null;

export function registerCommands(palette, exporter, shortcuts) {
    [
        new Command("file.open", () => actions.open()),
        new Command("file.open-url", () => actions.openUrl()),
        new Command(
            "file.export",
            () => exporter.open(),
            () => hasData() && Boolean(store.rendered),
        ),
        new Command("file.save", () => project.save(), hasData),
        new Command("file.save-as", () => project.save(true), hasData),
        new Command("data.paste", () => actions.pasteClipboard()),
        new Command("data.find", () => finder.open(), hasData),
        new Command(
            "edit.undo",
            () => processes.undo(),
            () => store.history.undo,
            { fields: false },
        ),
        new Command(
            "edit.redo",
            () => processes.redo(),
            () => store.history.redo,
            { fields: false },
        ),
        new Command("data.preview", () => store.set({ mode: "table" }), hasData),
        new Command("data.stats", () => store.set({ mode: "table" }), hasData),
        new Command(
            "data.cache",
            () => actions.cache(),
            () => Boolean(store.usage),
        ),
        new Command("chart.new", () => store.set({ mode: "chart" }), hasData),
        new Command("chart.suggest", () => store.set({ mode: "chart" }), hasData),
        new Command(
            "chart.copy",
            () => actions.copyChart(),
            () => hasData() && Boolean(store.rendered),
        ),
        new Command("view.palette", () => palette.open()),
        new Command("view.shortcuts", () => shortcuts.open()),
        new Command("view.theme", () => actions.theme()),
        new Command("view.layout", () => actions.resetLayout()),
        new Command("view.activity", () => actions.activity()),
        new Command("view.tab-new", () => tabs.open(), hasData),
        new Command(
            "view.tab-close",
            () => tabs.close(),
            () => store.tab !== null,
        ),
        new Command(
            "view.tab-next",
            () => tabs.step(1),
            () => store.tabs.length > 1,
        ),
        new Command(
            "view.tab-previous",
            () => tabs.step(-1),
            () => store.tabs.length > 1,
        ),
    ].forEach((command) => commands.register(command));
}
