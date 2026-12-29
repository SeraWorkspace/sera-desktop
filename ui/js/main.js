import { call, desktop, onDrop, onMenu } from "./core/ipc.js";
import { store } from "./core/store.js";
import { engine } from "./engine/engine.js";
import { catalog } from "./engine/catalog.js";
import { adopt, discover } from "./engine/families.js";
import { aggregates } from "./engine/aggregate.js";
import { calculations } from "./engine/calculations.js";
import { grains } from "./engine/grains.js";
import { actions } from "./commands/actions.js";
import { registerCommands } from "./commands/catalog.js";
import { commands } from "./commands/registry.js";
import { Dock } from "./layout/dock.js";
import { focus } from "./layout/focus.js";
import { layout } from "./layout/layout.js";
import { overlays } from "./layout/overlays.js";
import { preferences } from "./layout/preferences.js";
import { translator } from "./core/i18n.js";
import { Splitter } from "./layout/splitter.js";
import { ChartView } from "./views/chart.js";
import { BoardView } from "./views/board.js";
import { InsightsView } from "./views/insights.js";
import { insights } from "./commands/insights.js";
import { ModelsView } from "./views/models.js";
import { models } from "./commands/models.js";
import { contracts } from "./commands/contracts.js";
import { ContractDialog } from "./views/contract.js";
import { CanvasView } from "./views/canvas.js";
import { PivotView } from "./views/pivot.js";
import { pivots } from "./commands/pivot.js";
import { space } from "./commands/canvas.js";
import { board } from "./commands/board.js";
import { TileDialog } from "./views/tile.js";
import { paints } from "./commands/paints.js";
import { PaintDialog } from "./views/paint.js";
import { formulas } from "./commands/formulas.js";
import { FormulaDialog } from "./views/formula.js";
import { cleaning } from "./commands/cleaning.js";
import { CleanDialog } from "./views/clean.js";
import { Grid } from "./views/grid.js";
import { autosave } from "./commands/autosave.js";
import { journal } from "./commands/journal.js";
import { tabs } from "./commands/tabs.js";
import { project } from "./commands/project.js";
import { reports } from "./commands/report.js";
import { recent } from "./commands/recent.js";
import { scripts } from "./commands/scripts.js";
import { windows } from "./commands/windows.js";
import { publisher } from "./commands/publish.js";
import { PublishDialog } from "./views/publish.js";
import { plugins } from "./commands/plugins.js";
import { PluginManager } from "./views/plugins.js";
import { LibraryDialog } from "./views/library.js";
import { PythonDialog } from "./views/python.js";
import { DiffDialog } from "./views/diff.js";
import { versions } from "./commands/versions.js";
import { runs } from "./commands/runs.js";
import { FlowDialog } from "./views/flow.js";
import { ColumnDialog } from "./views/column.js";
import { columns } from "./commands/columns.js";
import { CrashDialog } from "./views/crashes.js";
import { KernelDialog } from "./views/kernel.js";
import { FiguresDialog } from "./views/figures.js";
import { HistoryDialog } from "./views/history.js";
import { MemoryDialog } from "./views/memory.js";
import { LogsDialog } from "./views/logs.js";
import { ScheduleDialog } from "./views/schedules.js";
import { schedules } from "./commands/schedules.js";
import { UpdatesDialog } from "./views/updates.js";
import { updates } from "./commands/updates.js";
import { ReportDialog } from "./views/report.js";
import { NotebookView } from "./views/notebook.js";
import { SendDialog } from "./notebook/send.js";
import { StepDialog } from "./notebook/steps.js";
import { crashes } from "./commands/crashes.js";
import { ScriptEditor } from "./views/editor.js";
import { CodeDialog } from "./views/code.js";
import { ExportDialog } from "./views/export.js";
import { PresentView } from "./views/present.js";
import { RecoveryDialog } from "./views/recovery.js";
import { SectionsDialog } from "./views/sections.js";
import { HostDialog, JoinDialog } from "./views/session.js";
import { live } from "./commands/live.js";
import { ShortcutsDialog } from "./views/shortcuts.js";
import { ThemeStudio } from "./views/studio.js";
import { AppearanceStudio } from "./views/appearance.js";
import { wardrobe } from "./engine/appearance.js";
import { UrlDialog } from "./views/url.js";
import { ConnectDialog } from "./views/connect.js";
import { CombineDialog } from "./views/combine.js";
import { combine } from "./commands/combine.js";
import { ReconcileDialog } from "./views/reconcile.js";
import { reconciliation } from "./commands/reconcile.js";
import { StreamDialog } from "./views/stream.js";
import { streams } from "./commands/streams.js";
import { Palette } from "./views/palette.js";
import { StatusBar } from "./views/statusbar.js";
import { TabStrip } from "./views/tabs.js";
import { toasts } from "./views/toast.js";
import { Toolbar } from "./views/toolbar.js";
import { Welcome } from "./views/welcome.js";

const $ = (id) => document.getElementById(id);

class Shell {
    constructor() {
        this.palette = new Palette($("palette"));
        this.exporter = new ExportDialog($("export"));
        this.coder = new CodeDialog($("code"));
        this.presenter = new PresentView($("present"));
        this.recovery = new RecoveryDialog($("recovery"));
        this.shortcuts = new ShortcutsDialog($("shortcuts"));
        this.studio = new ThemeStudio($("theme-studio"));
        actions.sections = new SectionsDialog($("sections"));
        actions.urls = new UrlDialog($("url"));
        actions.connections = new ConnectDialog($("connect"));
        combine.attach(new CombineDialog($("combine")));
        reconciliation.attach(new ReconcileDialog($("reconcile")));
        streams.dialog = new StreamDialog($("stream"));
        board.attach(new TileDialog($("tile")));
        paints.attach(new PaintDialog($("paint")));
        formulas.attach(new FormulaDialog($("formula")));
        cleaning.attach(new CleanDialog($("clean")));
        actions.plugins = new PluginManager($("plugins"));
        actions.library = new LibraryDialog($("library"));
        actions.appearance = new AppearanceStudio($("appearance"));
        actions.python = new PythonDialog($("python"));
        publisher.attach(new PublishDialog($("publish")));
        actions.diff = new DiffDialog($("diff"));
        versions.attach(actions.diff);
        runs.attach();
        actions.flow = new FlowDialog($("flow"));
        columns.attach(new ColumnDialog($("column"), actions.python));
        actions.crashes = new CrashDialog($("crashes"));
        actions.kernel = new KernelDialog($("kernel"));
        actions.figures = new FiguresDialog($("figures"));
        actions.history = new HistoryDialog($("history"));
        actions.memory = new MemoryDialog($("memory"));
        actions.logs = new LogsDialog($("logs"));
        actions.schedules = new ScheduleDialog($("schedules"));
        actions.updates = new UpdatesDialog($("updates"));
        actions.report = new ReportDialog($("report"));
        actions.sender = new SendDialog($("send"));
        actions.contract = new ContractDialog($("contract"));
        actions.stepper = new StepDialog($("step"));
        scripts.attach(new ScriptEditor($("script-editor")), actions.python);
        this.sessions = { host: new HostDialog($("host")), join: new JoinDialog($("join")) };
        this.screens = {
            welcome: new Welcome($("welcome")),
            table: new Grid($("table")),
            chart: new ChartView($("chart"), this.exporter),
            board: new BoardView($("board")),
            insights: new InsightsView($("insights")),
            models: new ModelsView($("models")),
            canvas: new CanvasView($("canvas"), actions),
            pivot: new PivotView($("pivot")),
            notebook: new NotebookView($("notebook")),
        };
        store.on("change", () => this.layout());
        store.on("chart", () => store.rendered && store.set({ rendered: "" }));
        wardrobe.on("worn", () => {
            const screen = this.screens[document.body.dataset.screen];
            (screen === this.screens.chart || screen === this.screens.board) && screen.render();
        });
    }

    layout() {
        const screen =
            store.mode === "notebook" && store.notebook ? "notebook" : store.active === null ? "welcome" : store.mode;
        document.body.dataset.screen = screen;
        Object.entries(this.screens).forEach(([name, view]) => {
            const visible = name === screen;
            view.root.hidden = !visible;
            visible || (view.shown = null);
            if (visible && view.shown !== `${store.active}:${screen}`) {
                view.shown = `${store.active}:${screen}`;
                view.render();
            }
        });
    }

    workspace() {
        new Dock($("dock-left"), "left").render();
        new Dock($("dock-right"), "right").render();
        new Splitter($("split-left"), "left", 1);
        new Splitter($("split-right"), "right", -1);
        new Toolbar($("toolbar")).mount();
        new StatusBar($("status")).mount();
        new TabStrip($("tabs")).mount();
    }

    async recover() {
        const found = await call("recovery.check");
        if (found.available) {
            (await this.recovery.ask(found))
                ? await project.recover(actions).catch((error) => toasts.error(error))
                : await call("recovery.discard");
        }
        autosave.start();
        journal.start();
    }

    async boot() {
        toasts.attach($("toasts"));
        registerCommands(
            this.palette,
            this.exporter,
            this.shortcuts,
            this.sessions,
            this.studio,
            this.coder,
            this.presenter,
        );
        commands.listen(window);
        overlays.watch(window);
        focus.start();
        if (!desktop()) {
            toasts.show("Open this page from Sera Desktop to load data", "error");
            return;
        }
        const [info, families, samples, menu, processCatalog] = await Promise.all([
            call("app.info"),
            discover(),
            call("samples.list"),
            call("app.commands"),
            call("processes.catalog"),
            plugins.start(),
            grains.load(),
            calculations.load(),
            preferences.load(),
            aggregates.load(),
        ]);
        commands.describe(menu);
        translator.on("change", (locale) =>
            call("menu.label", { words: Object.fromEntries(locale.words) }).catch(() => {}),
        );
        preferences.on("language", (id) => translator.use(id));
        await translator.use(preferences.get("language", "auto"));
        actions.restoreTheme();
        wardrobe.restore();
        layout.load();
        recent.start();
        store.set({ info, families, samples, processCatalog, suggestions: [], brand: preferences.get("brand", null) });
        catalog.watch((wire) => actions.adopt(adopt(wire)));
        this.workspace();
        tabs.start(actions);
        board.start();
        insights.start();
        models.start();
        contracts.start();
        space.start();
        pivots.start();
        await live.start(actions);
        await scripts.start();
        const launch = await windows.start();
        await actions.refresh();
        this.layout();
        window.addEventListener("paste", (event) => {
            if (event.target.closest?.("input, textarea, select, [contenteditable]")) return;
            const text = event.clipboardData?.getData("text/plain");
            if (!text) return;
            event.preventDefault();
            actions.paste(text).catch((error) => toasts.error(error));
        });
        onMenu((id) => commands.picked(id));
        const sync = () => commands.sync((states) => call("menu.enable", { states })).catch(() => {});
        store.on("change", () => queueMicrotask(sync));
        translator.on("change", () => queueMicrotask(sync));
        sync();
        onDrop((paths) =>
            paths.reduce(
                (chain, path) => chain.then(() => actions.openPath(path)).catch((error) => toasts.error(error)),
                Promise.resolve(),
            ),
        );
        const loading = engine.load().then(
            () => store.set({ engine: "ready" }),
            (error) => {
                store.set({ engine: "missing" });
                toasts.error(error);
            },
        );

        if (launch.export) return this.export(launch, loading);

        await this.recover();
        (await crashes.pending().catch(() => false)) && (await actions.crashes.open());
        launch.project && (await actions.openPath(launch.project).catch((error) => toasts.error(error)));
        launch.detached || updates.startup().catch(() => null);
    }

    async export(launch, loading) {
        await loading;
        project.strict = true;

        const open = async () => {
            if (!launch.project) throw new Error("refresh needs a project to export");
            await actions.openPath(launch.project);
        };

        await reports.headless(launch.export, open);
    }
}

window.addEventListener("unhandledrejection", (event) => toasts.error(event.reason));
crashes.watch();
schedules.watch();
new Shell().boot().catch((error) => toasts.error(error));
