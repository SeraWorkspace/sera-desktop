import { call, dialog } from "../core/ipc.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { live } from "./live.js";
import { processes } from "./processes.js";

const WATCH = 2000;
const BLANK = { steps: [] };

const named = (path) => String(path).split(/[\\/]/).pop();

const filters = (languages) => [
    { name: "Script", extensions: languages.map((language) => language.extension) },
    ...languages.map((language) => ({ name: `${language.title} script`, extensions: [language.extension] })),
];

const OPENERS = new Map([
    ["rhai", (actions, file) => actions.create(file)],
    ["python", (actions, file) => actions.python.open(file)],
]);

class ScriptActions {
    #editor = null;
    #timer = 0;
    #busy = false;
    #writes = Promise.resolve();
    #written = 0;
    python = null;

    attach(editor, python) {
        this.#editor = editor;
        this.python = python;
    }

    get editable() {
        return live.mode === "off" || live.editing;
    }

    get steps() {
        return store.pipeline.steps ?? [];
    }

    async start() {
        const [scriptCatalog, library, scriptLanguages] = await Promise.all([
            call("scripts.catalog"),
            call("scripts.library"),
            call("files.languages"),
        ]);
        store.set({ scriptCatalog, library, scriptLanguages });
        clearInterval(this.#timer);
        this.#timer = setInterval(() => this.watch(), WATCH);
    }

    clear() {
        store.set({
            pipeline: BLANK,
            scriptFaults: [],
            scriptLogs: [],
            scriptHits: [],
            scriptOutputs: [],
            scriptFolder: "",
        });
    }

    adopt(state) {
        store.set({
            pipeline: { ...BLANK, ...state.pipeline },
            scriptFaults: state.faults,
            scriptLogs: state.logs,
            scriptHits: state.hits ?? [],
            scriptFolder: state.folder,
            scriptOutputs: state.outputs?.length ? state.outputs : store.scriptOutputs,
        });
    }

    async load(id) {
        store.set({ scriptOutputs: [] });
        this.adopt(await call("scripts.get", { id }));
    }

    report(outputs = []) {
        const written = outputs.filter((o) => !o.error);
        const reasons = [...new Set(outputs.filter((o) => o.error).map((o) => o.error))];
        written.length && toasts.show(`Saved ${written.map((o) => o.name).join(", ")}`);
        reasons.forEach((reason) =>
            toasts.show(
                `${outputs
                    .filter((o) => o.error === reason)
                    .map((o) => o.name)
                    .join(", ")}: ${reason}`,
                "error",
            ),
        );
    }

    async settle(id, state) {
        if (id !== store.active) return;
        this.adopt(state);
        this.report(state.outputs);
        store.set({ usage: await call("app.usage") });
        await processes.load(id);
        await processes.settle(id, state.dataset);
    }

    async apply(pipeline) {
        const id = store.active;
        if (id === null) return;
        store.set({ pipeline });
        const turn = ++this.#written;
        const write = this.#writes.then(() => call("scripts.set", { id, pipeline }));
        this.#writes = write.catch(() => null);
        const state = await write;
        turn === this.#written && (await this.settle(id, state));
    }

    async run() {
        const id = store.active;
        if (id === null) return;
        await this.settle(id, await call("scripts.run", { id }));
    }

    async fresh() {
        const id = store.active;
        if (id === null) return;
        await this.settle(id, await call("scripts.fresh", { id }));
        toasts.show("Ran every script again, without the cache");
    }

    cached(index) {
        return store.scriptHits.includes(index);
    }

    change(patch) {
        return this.apply({ ...store.pipeline, ...patch });
    }

    list(steps) {
        return this.change({ steps });
    }

    update(index, patch) {
        return this.list(this.steps.map((s, i) => (i === index ? { ...s, ...patch } : s)));
    }

    toggle(index) {
        return this.update(index, { enabled: !this.steps[index].enabled });
    }

    remove(index) {
        return this.list(this.steps.filter((_, i) => i !== index));
    }

    move(index, at) {
        const steps = [...this.steps];
        const [moved] = steps.splice(index, 1);
        steps.splice(at > index ? at - 1 : at, 0, moved);
        return this.list(steps);
    }

    fault(index) {
        return store.scriptFaults.find((f) => f.index === index) ?? null;
    }

    async edit(index) {
        const step = this.steps[index];
        const saved = await this.#editor.edit(step, this.fault(index), { readonly: !this.editable });
        if (!saved) return;
        saved.library && (await this.keep(saved));
        await this.update(index, { name: saved.name, code: saved.code });
    }

    async create(draft = { name: `Script ${this.steps.length + 1}`, code: store.scriptCatalog.example ?? "" }) {
        const saved = await this.#editor.edit(draft, null);
        if (!saved) return;
        saved.library && (await this.keep(saved));
        await this.list([...this.steps, { name: saved.name, code: saved.code, enabled: true }]);
    }

    languages(id) {
        return store.scriptLanguages.filter((language) => !id || language.id === id);
    }

    async pick(id) {
        const languages = this.languages(id);
        const path = await dialog().open({ multiple: false, directory: false, filters: filters(languages) });
        const file = path ? await call("files.read", { path }) : null;
        if (file && !languages.some((language) => language.id === file.language))
            throw new Error(`${file.file} is not a ${languages.map((language) => language.title).join(" or ")} script`);
        return file;
    }

    async import() {
        const file = await this.pick();
        file && (await OPENERS.get(file.language)(this, file));
    }

    async write(name, code, id) {
        const [language] = this.languages(id);
        const path = await dialog().save({
            defaultPath: `${name || "script"}.${language.extension}`,
            filters: filters([language]),
        });
        if (!path) return null;
        const file = await call("files.write", { path, code });
        toasts.show(`Saved ${file.file}`);
        return file;
    }

    append({ name, code }) {
        return this.list([...this.steps, { name, code, enabled: true }]);
    }

    insert(id) {
        const kept = store.library.find((k) => k.id === id);
        return kept && this.append(kept);
    }

    async keep(script) {
        const saved = await call("scripts.keep", {
            script: { id: script.id ?? "", name: script.name, code: script.code },
        });
        store.set({ library: saved.library });
        toasts.show(`${saved.name} saved to your library`);
    }

    async revise(id) {
        const kept = store.library.find((k) => k.id === id);
        if (!kept) return;
        const saved = await this.#editor.edit(kept, null, { library: true });
        saved && (await this.keep({ ...saved, id }));
    }

    async forget(id) {
        const left = await call("scripts.forget", { id });
        store.set({ library: left.library });
        toasts.show(`${left.name} removed from your library`);
    }

    async folder() {
        const picked = await dialog().open({ directory: true, multiple: false, defaultPath: store.scriptFolder });
        picked && (await this.change({ folder: picked }));
    }

    async watch() {
        if (this.#busy || live.mode === "guest") return;
        const watched = store.datasets.filter((d) => d.scripts > 0);
        if (!watched.length) return;
        this.#busy = true;
        try {
            for (const dataset of watched) {
                const state = await call("datasets.reload", { id: dataset.id }).catch(() => ({ changed: false }));
                if (!state.changed) continue;
                store.set({ datasets: store.datasets.map((d) => (d.id === dataset.id ? state.dataset : d)) });
                toasts.show(`${named(dataset.name)} changed on disk, scripts ran again`);
                await this.settle(dataset.id, state);
            }
        } finally {
            this.#busy = false;
        }
    }
}

export const scripts = new ScriptActions();
