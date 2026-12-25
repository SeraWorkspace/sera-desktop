import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { families } from "../engine/families.js";
import { methods } from "../engine/methods.js";
import { actions as columnActions, ColumnAction } from "./columns.js";
import { notebooks } from "./notebooks.js";
import { scripts } from "./scripts.js";
import { actions } from "./actions.js";
import { toasts } from "../views/toast.js";
import { insights } from "./insights.js";

const quoted = (text) => JSON.stringify(String(text));

class Point {
    #owned = [];

    constructor(id) {
        this.id = id;
    }

    get commands() {
        return false;
    }

    enabled() {
        return true;
    }

    run() {
        return null;
    }

    attach() {
        return null;
    }

    detach() {}

    sync(items) {
        this.#owned.forEach((item) => this.detach(item));
        this.#owned = items.filter((item) => this.attach(item) !== null);
    }
}

class ColumnActions extends Point {
    attach(item) {
        return columnActions.register(
            new ColumnAction(
                item.id,
                item.title,
                (column) => this.apply(item, column),
                (column) => scripts.editable && (!item.kinds.length || item.kinds.includes(column.kind)),
            ),
        );
    }

    detach(item) {
        columnActions.unregister(item.id);
    }

    apply(item, column) {
        actions.reveal("scripts");
        return scripts.append({
            name: `${item.title}: ${column.name}`,
            code: `table.${item.transform}(${quoted(column.name)});\n`,
        });
    }
}

class Snippets extends Point {
    get commands() {
        return true;
    }

    run(item) {
        return notebooks.insert(item.code, item.kind);
    }
}

class Presets extends Point {
    get commands() {
        return true;
    }

    enabled() {
        return store.active !== null;
    }

    run(item) {
        if (!families.has(item.family)) return toasts.error(`${item.title}: no chart family named ${item.family}`);
        const missing = item.methods.filter((method) => !methods.has(method.name)).map((method) => method.name);
        missing.length && toasts.show(`${item.title}: skipped ${missing.join(", ")}, not in this SeraPlot`);
        store.set({ mode: "chart" });
        store.setChart({
            family: item.family,
            variant: item.variant,
            params: item.params,
            methods: item.methods
                .filter((method) => methods.has(method.name))
                .map((method) => ({ name: method.name, args: method.args, enabled: true })),
            example: false,
        });
        return toasts.show(`Applied the chart preset ${item.title}`);
    }
}

class Detectors extends Point {
    #listed = "";

    sync(items) {
        super.sync(items);
        const listed = JSON.stringify(items.map((item) => item.id));
        if (listed === this.#listed) return;
        this.#listed = listed;
        insights.reload();
    }
}

export const points = new Registry();
points.register(new ColumnActions("columnActions"));
points.register(new Snippets("snippets"));
points.register(new Presets("presets"));
points.register(new Point("themes"));
points.register(new Detectors("detectors"));

export function contributions(listed) {
    const loaded = listed.plugins.filter((plugin) => plugin.loaded);
    const given = (point) => loaded.flatMap((plugin) => plugin.contributes?.[point.id] ?? []);
    points.all().forEach((point) => point.sync(given(point)));
    return points
        .all()
        .filter((point) => point.commands)
        .flatMap((point) =>
            given(point).map((item) => ({
                id: item.id,
                source: item,
                run: () => point.run(item),
                enabled: () => point.enabled(item),
            })),
        );
}
