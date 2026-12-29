import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { camera } from "../engine/camera.js";
import { crafter } from "../engine/craft.js";
import { focus } from "../layout/focus.js";
import { board } from "./board.js";
import { space } from "./canvas.js";
import { actions } from "./actions.js";
import { finder } from "./find.js";
import { processes } from "./processes.js";
import { project } from "./project.js";
import { scripts } from "./scripts.js";
import { Command, commands } from "./registry.js";
import { tools } from "./tools.js";
import { live } from "./live.js";
import { tabs } from "./tabs.js";
import { windows } from "./windows.js";
import { publisher } from "./publish.js";
import { notebooks } from "./notebooks.js";
import { locales, translator } from "../core/i18n.js";
import { preferences } from "../layout/preferences.js";
import { folder, notebook } from "../flow/sources.js";
import { versions } from "./versions.js";
import { combine } from "./combine.js";
import { reconciliation } from "./reconcile.js";
import { formulas } from "./formulas.js";
import { cleaning } from "./cleaning.js";
import { runs } from "./runs.js";
import { time } from "./timeline.js";
import { reports } from "./report.js";
import { selection } from "./selection.js";
import { streams } from "./streams.js";
import { generator } from "../notebook/generated.js";

const hasData = () => store.active !== null;

const SCRUB = ".timeline-scrub";

const travels = () => hasData() && !time.guest;

const scrub = (by) => {
    time.step(by);
    actions.reveal("timeline", SCRUB);
};
const inNotebook = () => store.notebook !== null && store.mode === "notebook";

const NOTEBOOK_COMMANDS = [
    ["notebook.run", () => notebooks.run()],
    ["notebook.run-all", () => notebooks.runAll()],
    ["notebook.run-selected", () => notebooks.runSelected()],
    ["notebook.add-code", () => notebooks.add("code")],
    ["notebook.add-markdown", () => notebooks.add("markdown")],
    ["notebook.duplicate", () => notebooks.duplicate()],
    ["notebook.delete", () => notebooks.remove()],
    ["notebook.move-up", () => notebooks.move(store.cell, -1)],
    ["notebook.move-down", () => notebooks.move(store.cell, 1)],
    ["notebook.restart", () => notebooks.restart()],
    ["notebook.interrupt", () => notebooks.interrupt()],
    ["notebook.rerun", () => notebooks.toggleRerun()],
    ["notebook.kernel", () => actions.kernel.open()],
    ["notebook.install", () => actions.kernel.open("install")],
    ["notebook.variables", () => notebooks.toggleVariables()],
    ["notebook.charts", () => actions.figures.open()],
    ["notebook.history", () => actions.history.open()],
    ["notebook.memory", () => actions.memory.open()],
    [
        "notebook.flow",
        () =>
            actions.flow.open(notebook(notebooks.cells), {
                key: `notebook:${store.notebook?.path ?? ""}`,
                name: store.notebook?.name,
                folder: folder(store.notebook?.path),
            }),
    ],
    ["notebook.report", () => actions.report.open()],
    ["notebook.share", () => notebooks.share()],
    [
        "notebook.generate",
        () =>
            generator.open(
                document.querySelector("#notebook .notebook-generate") ?? document.querySelector("#notebook"),
            ),
    ],
    ["notebook.data", () => actions.sender.open()],
    ["notebook.step", () => actions.stepper.open()],
];

const hosting = () => store.live.mode === "host";
const solo = () => store.live.mode === "off";
const shared = () => !solo();

export function registerCommands(palette, exporter, shortcuts, sessions, studio, coder, presenter) {
    [
        new Command("file.open", () => actions.open()),
        new Command("file.open-url", () => actions.openUrl()),
        new Command("file.connect", () => actions.connect()),
        new Command("file.open-folder", () => combine.openFolder()),
        new Command(
            "file.export",
            () => exporter.open(),
            () => hasData() && Boolean(store.rendered),
        ),
        new Command("file.publish", () => publisher.open(), hasData),
        new Command(
            "file.export-dashboard",
            () => reports.export(),
            () => store.board.length > 0,
        ),
        new Command("file.window", () => windows.create()),
        new Command("file.notebook", () => notebooks.create()),
        new Command("help.updates", () => actions.updates.open()),
        new Command("help.docs", () => call("help.docs")),
        ...NOTEBOOK_COMMANDS.map(([id, run]) => new Command(id, run, inNotebook)),
        new Command("file.save", () => project.save(), hasData),
        new Command("file.save-as", () => project.save(true), hasData),
        new Command("data.paste", () => actions.pasteClipboard()),
        new Command("data.find", () => finder.open(), hasData),
        new Command(
            "edit.undo",
            () => (crafter.active && crafter.history.undo ? crafter.undo() : processes.undo()),
            () => store.history.undo || (crafter.active && crafter.history.undo),
            { fields: false },
        ),
        new Command(
            "edit.redo",
            () => (crafter.active && crafter.history.redo ? crafter.redo() : processes.redo()),
            () => store.history.redo || (crafter.active && crafter.history.redo),
            { fields: false },
        ),
        new Command(
            "data.script-new",
            async () => {
                actions.reveal("scripts");
                await scripts.create();
            },
            () => hasData() && scripts.editable,
        ),
        new Command(
            "data.scripts-run",
            () => scripts.run(),
            () => hasData() && scripts.editable && scripts.steps.length > 0,
        ),
        new Command(
            "data.scripts-fresh",
            () => scripts.fresh(),
            () => hasData() && scripts.editable && scripts.steps.length > 0,
        ),
        new Command("data.preview", () => store.set({ mode: "table" }), hasData),
        new Command("data.stats", () => store.set({ mode: "table" }), hasData),
        new Command(
            "data.cache",
            () => actions.cache(),
            () => Boolean(store.usage),
        ),
        new Command(
            "data.cache-clear",
            () => actions.clearCache(),
            () => Boolean(store.usage?.disk?.files),
        ),
        new Command("data.explore", () => actions.reveal("explorer"), hasData),
        new Command("data.code", () => actions.reveal("code"), hasData),
        new Command("data.notebook", () => actions.sender.open(), hasData),
        new Command(
            "data.copy",
            () => selection.copy(),
            () => hasData() && Boolean(store.selection),
        ),
        new Command(
            "data.version",
            () => versions.save().then(() => actions.reveal("versions")),
            () => hasData() && store.live.mode !== "guest",
        ),
        new Command("data.diff", () => versions.compare(), hasData),
        new Command("data.formula", () => formulas.add(), hasData),
        new Command("data.clean", () => cleaning.open(), hasData),
        new Command("view.time-machine", () => actions.reveal("timeline", SCRUB), travels),
        new Command("edit.checkpoint", () => time.checkpoint("").then(() => actions.reveal("timeline")), travels),
        new Command("edit.compare-moments", () => time.compare(), travels),
        new Command("edit.previous-moment", () => scrub(-1), travels),
        new Command("edit.next-moment", () => scrub(1), travels),
        new Command(
            "data.reconcile",
            () => reconciliation.open(),
            () => hasData() && reconciliation.ready(),
        ),
        new Command(
            "data.combine",
            () => combine.join(),
            () => hasData() && store.datasets.length > 1,
        ),
        new Command(
            "data.combine-refresh",
            () => combine.refresh(),
            () => hasData() && Boolean(combine.folderOf()),
        ),
        new Command(
            "data.capture",
            () => runs.take().then(() => actions.reveal("runs")),
            () => hasData() && store.live.mode !== "guest",
        ),
        new Command(
            "data.export",
            () => actions.exportData(),
            () => hasData() && store.live.mode !== "guest",
        ),
        new Command(
            "data.stream",
            () => streams.start(actions),
            () => store.live.mode !== "guest",
        ),
        new Command(
            "data.stream-stop",
            () => streams.stop(),
            () => Boolean(streams.active?.running),
        ),
        new Command(
            "data.stream-save",
            () => streams.save(),
            () => Boolean(streams.active),
        ),
        new Command("chart.new", () => store.set({ mode: "chart" }), hasData),
        new Command("chart.suggest", () => store.set({ mode: "chart" }), hasData),
        new Command(
            "chart.copy",
            () => actions.copyChart(),
            () => hasData() && Boolean(store.rendered),
        ),
        new Command(
            "chart.detach",
            () => windows.detach(),
            () => hasData() && Boolean(tabs.current?.chart),
        ),
        new Command(
            "chart.camera-reset",
            () => camera.move("reset"),
            () => camera.available,
        ),
        new Command(
            "chart.camera-spin",
            () => camera.move("spin"),
            () => camera.available,
        ),
        new Command(
            "chart.theme-studio",
            () => studio.open(),
            () => hasData() && Boolean(store.chart.family),
        ),
        new Command(
            "chart.pin",
            () => board.pin(),
            () => hasData() && Boolean(store.chart.family),
        ),
        new Command(
            "chart.code",
            () => coder.open(),
            () => hasData() && Boolean(store.chart.family),
        ),
        new Command("chart.from-code", () => coder.blank()),
        new Command(
            "chart.craft",
            () => {
                store.set({ mode: "chart" });
                tools.get("craft").run();
            },
            () => hasData() && Boolean(store.chart.family),
        ),
        new Command("view.data", () => store.set({ mode: "table" }), hasData),
        new Command("view.chart", () => store.set({ mode: "chart" }), hasData),
        new Command("chart.library", () => actions.library.open(), solo),
        new Command("view.board", () => store.set({ mode: "board" }), hasData),
        new Command("view.insights", () => store.set({ mode: "insights" }), hasData),
        new Command("view.models", () => store.set({ mode: "models" }), hasData),
        new Command("view.canvas", () => store.set({ mode: "canvas" }), hasData),
        new Command("view.pivot", () => store.set({ mode: "pivot" }), hasData),
        new Command(
            "view.canvas-note",
            () => {
                store.set({ mode: "canvas" });
                requestAnimationFrame(() => document.dispatchEvent(new CustomEvent("canvas-note")));
            },
            hasData,
        ),
        new Command(
            "view.canvas-arrange",
            () => {
                store.set({ mode: "canvas" });
                space.arrange();
            },
            hasData,
        ),
        new Command(
            "view.present",
            () => (presenter.open ? presenter.close() : presenter.start()),
            () => store.tabs.some((tab) => tab.chart?.family) || store.board.length > 0,
        ),
        new Command("view.palette", () => palette.open()),
        new Command("view.region-next", () => focus.cycle(1)),
        new Command("view.region-previous", () => focus.cycle(-1)),
        new Command("view.shortcuts", () => shortcuts.open()),
        new Command("view.theme", () => actions.theme()),
        new Command("view.appearance", () => actions.appearance.open()),
        ...locales.all().map(
            (locale) =>
                new Command(
                    `view.language-${locale.id}`,
                    () => preferences.set("language", locale.id),
                    () => translator.locale !== locale,
                ),
        ),
        new Command("view.layout", () => actions.resetLayout()),
        new Command("view.activity", () => actions.activity()),
        new Command("view.logs", () => actions.logs.open()),
        new Command("view.scripts", () => actions.reveal("scripts")),
        new Command("view.plugins", () => actions.plugins.open()),
        new Command("view.plugins-browse", () => actions.plugins.open("browse")),
        new Command("view.crashes", () => actions.crashes.open()),
        new Command(
            "data.python",
            () => actions.python.open(),
            () => hasData() && store.live.mode !== "guest",
        ),
        new Command(
            "data.flow",
            () => actions.flow.open(),
            () => hasData() && store.live.mode !== "guest",
        ),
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
        new Command("live.host", () => sessions.host.open(), solo),
        new Command("live.join", () => sessions.join.open(), solo),
        new Command("live.copy", () => live.copy(), hosting),
        new Command("live.follow", () => live.toggle(), shared),
        new Command("live.stop", () => live.stop(), shared),
    ].forEach((command) => commands.register(command));
}
