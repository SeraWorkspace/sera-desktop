import { call, desktop, onDrop } from "./core/ipc.js";
import { store } from "./core/store.js";
import { engine } from "./engine/engine.js";
import { actions } from "./commands/actions.js";
import { registerCommands } from "./commands/catalog.js";
import { commands } from "./commands/registry.js";
import { ChartView } from "./views/chart.js";
import { Grid } from "./views/grid.js";
import { Inspector } from "./views/inspector.js";
import { Palette } from "./views/palette.js";
import { Sidebar } from "./views/sidebar.js";
import { StatusBar } from "./views/statusbar.js";
import { toasts } from "./views/toast.js";
import { Toolbar } from "./views/toolbar.js";
import { Welcome } from "./views/welcome.js";

const $ = (id) => document.getElementById(id);

class Shell {
    constructor() {
        this.palette = new Palette($("palette"));
        this.views = {
            welcome: new Welcome($("welcome")),
            table: new Grid($("table")),
            chart: new ChartView($("chart")),
        };
        [
            new Toolbar($("toolbar")),
            new Sidebar($("sidebar")),
            new Inspector($("inspector")),
            new StatusBar($("status")),
        ].forEach((v) => v.mount());
        store.on("change", () => this.layout());
        store.on("chart", () => (store.rendered = ""));
    }

    layout() {
        const screen = store.active === null ? "welcome" : store.mode;
        document.body.dataset.screen = screen;
        Object.entries(this.views).forEach(([name, view]) => {
            const visible = name === screen;
            view.root.hidden = !visible;
            if (visible && view.shown !== store.active + screen) {
                view.shown = store.active + screen;
                view.render();
            }
        });
    }

    async boot() {
        toasts.attach($("toasts"));
        actions.restoreTheme();
        registerCommands(this.palette);
        commands.listen(window);
        if (!desktop()) {
            toasts.show("Open this page from Sera Desktop to load data", "error");
            return;
        }
        const [info, families, samples, catalog] = await Promise.all([
            call("app.info"),
            call("charts.families"),
            call("samples.list"),
            call("app.commands"),
        ]);
        commands.describe(catalog);
        store.set({ info, families, samples, suggestions: [] });
        await actions.refresh();
        this.layout();
        onDrop((paths) =>
            paths.reduce(
                (chain, path) => chain.then(() => actions.openPath(path)).catch(toasts.error.bind(toasts)),
                Promise.resolve(),
            ),
        );
        engine.load().then(
            () => store.set({ engine: "ready" }),
            (error) => {
                store.set({ engine: "missing" });
                toasts.error(error);
            },
        );
    }
}

window.addEventListener("unhandledrejection", (event) => toasts.error(event.reason));
new Shell().boot().catch((error) => toasts.error(error));
