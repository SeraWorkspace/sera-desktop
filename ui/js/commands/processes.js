import { call } from "../core/ipc.js";
import { store } from "../core/store.js";
import { forms } from "../process/forms.js";
import { history } from "./history.js";
import { choose } from "../views/builder.js";

class ProcessActions {
    action(id) {
        return store.processCatalog.actions.find((a) => a.id === id);
    }

    form(process) {
        return forms.get(this.action(process.action)?.form);
    }

    adopt(state) {
        store.set({
            processes: state.processes,
            windows: state.windows ?? [],
            faults: state.faults,
            effects: state.effects ?? [],
            sourceColumns: state.columns,
        });
    }

    async load(id) {
        this.adopt(await call("processes.get", { id }));
    }

    async apply(processes, record = true) {
        const id = store.active;
        if (id === null) return;
        record && history.record(store.processes);
        const state = await call("processes.set", { id, processes });
        await this.settle(id, state.dataset, () => this.adopt(state));
    }

    async settle(id, dataset, adopt = () => {}) {
        const [schema, suggestions] = await Promise.all([call("table.schema", { id }), call("charts.suggest", { id })]);
        if (id !== store.active) return;
        const names = new Set(schema.map((c) => c.name));
        adopt();
        store.set({
            datasets: store.datasets.map((d) => (d.id === id ? dataset : d)),
            schema,
            suggestions,
            column: names.has(store.column) ? store.column : (schema[0]?.name ?? null),
            revision: store.revision + 1,
        });
        const bound = Object.values(store.chart.bindings).every((name) => !name || names.has(name));
        const family = bound ? store.chart.family : (suggestions[0]?.family ?? store.chart.family);
        bound || !family ? store.setChart({}) : choose(family);
    }

    undo() {
        const list = history.undo();
        return list ? this.apply(list, false) : Promise.resolve();
    }

    redo() {
        const list = history.redo();
        return list ? this.apply(list, false) : Promise.resolve();
    }

    blank(actionId) {
        const process = { action: actionId, enabled: true, column: "", operator: "", value: "", targets: [], rows: [] };
        return { ...process, ...forms.get(this.action(actionId).form).blank() };
    }

    add(actionId) {
        return this.apply([...store.processes, this.blank(actionId)]);
    }

    update(index, patch) {
        return this.apply(store.processes.map((p, i) => (i === index ? { ...p, ...patch } : p)));
    }

    toggle(index) {
        return this.update(index, { enabled: !store.processes[index].enabled });
    }

    remove(index) {
        return this.apply(store.processes.filter((_, i) => i !== index));
    }

    move(index, at) {
        const list = [...store.processes];
        const [moved] = list.splice(index, 1);
        list.splice(at > index ? at - 1 : at, 0, moved);
        return this.apply(list);
    }

    clear() {
        return this.apply([]);
    }

    async copy(from) {
        const state = await call("processes.get", { id: from });
        return this.apply([...store.processes, ...state.processes]);
    }

    gather(actionId, key, value) {
        const index = store.processes.findIndex((p) => p.action === actionId && p.enabled);
        if (index === -1) return this.apply([...store.processes, { ...this.blank(actionId), [key]: [value] }]);
        const current = store.processes[index][key];
        return current.includes(value) ? Promise.resolve() : this.update(index, { [key]: [...current, value] });
    }

    setKind(column, value) {
        const index = store.processes.findIndex((p) => p.action === "set_kind" && p.enabled && p.column === column);
        return index === -1
            ? this.apply([...store.processes, { ...this.blank("set_kind"), column, value }])
            : this.update(index, { value });
    }

    sorting(column) {
        return store.processes.find((p) => p.action === "sort_rows" && p.enabled && p.column === column)?.value ?? null;
    }

    sortBy(column) {
        const index = store.processes.findIndex((p) => p.action === "sort_rows" && p.enabled && p.column === column);
        if (index === -1) return this.apply([...store.processes, { ...this.blank("sort_rows"), column, value: "asc" }]);
        return store.processes[index].value === "asc" ? this.update(index, { value: "desc" }) : this.remove(index);
    }

    hideColumn(name) {
        return this.gather("hide_columns", "targets", name);
    }

    hideRow(row) {
        return this.gather("hide_rows", "rows", row);
    }
}

export const processes = new ProcessActions();
