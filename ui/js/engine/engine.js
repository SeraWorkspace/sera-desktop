const SCRIPT = "vendor/seraplot-web.js";
const BINARY = "vendor/seraplot_bg.wasm";

class Engine {
    #ready = null;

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

    async render(builder, kwargs) {
        await this.load();
        const build = window.SeraplotWASM[builder];
        if (typeof build !== "function") {
            throw new Error(`the engine has no ${builder}`);
        }
        return build(JSON.stringify(kwargs));
    }
}

export const engine = new Engine();
