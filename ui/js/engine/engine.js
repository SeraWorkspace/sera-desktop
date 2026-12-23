const SCRIPT = "vendor/seraplot-web.js";
const BINARY = "vendor/seraplot_bg.wasm";

class Engine {
    #ready = null;
    #tables = new Map();
    #remote = () => null;

    delegate(remote) {
        this.#remote = remote;
    }

    load() {
        this.#ready ??= new Promise((resolve, reject) => {
            const script = document.createElement("script");
            script.src = SCRIPT;
            script.onload = () => window.SeraplotWASM.__init(BINARY).then(resolve, reject);
            script.onerror = () => reject(new Error("the SeraPlot engine is missing, run scripts/sync-wasm.mjs"));
            document.head.append(script);
        });
        return this.#ready;
    }

    async table(name, ...args) {
        await this.load();
        const key = [name, ...args].join("\u0000");
        this.#tables.has(key) || this.#tables.set(key, JSON.parse(window.SeraplotWASM[name](...args)));
        return this.#tables.get(key);
    }

    catalog() {
        return this.table("chartVariants");
    }

    regions() {
        return this.table("mapRegions");
    }

    async version() {
        await this.load();
        return window.SeraplotWASM.version?.() ?? "";
    }

    ask(name, input) {
        return window.SeraplotWASM[name](JSON.stringify(input));
    }

    apply(html, name, args) {
        return window.SeraplotWASM.applyChartMethod(html, name, JSON.stringify(args));
    }

    async render(id, kwargs) {
        const remote = this.#remote(id, kwargs);
        if (remote) return remote;
        await this.load();
        const html = window.SeraplotWASM.call(id, JSON.stringify(kwargs));
        if (!html) throw new Error(`${id} needs more data than this chart provides`);
        return html;
    }
}

export const engine = new Engine();
