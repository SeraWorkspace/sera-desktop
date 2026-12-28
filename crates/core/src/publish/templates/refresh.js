const script = document.currentScript;
const slug = script.dataset.slug;
const source = script.dataset.source;
const folder = new URL("engine/", script.src);

const engine = () =>
    new Promise((resolve, reject) => {
        const tag = document.createElement("script");
        const binary = new URL("seraplot_bg.wasm", folder).href;

        tag.src = new URL("seraplot-web.js", folder).href;
        tag.onload = () => window.SeraplotWASM.__init(binary).then(resolve, reject);
        tag.onerror = () => reject(new Error(`${tag.src} did not load`));

        document.head.append(tag);
    });

const apply = (page, { name, args }) => {
    return window.SeraplotWASM.applyChartMethod(page, name, JSON.stringify(args ?? {}));
};

const draw = ({ family, kwargs, methods = [] }) => {
    const page = window.SeraplotWASM.call(family, JSON.stringify(kwargs));

    return methods.reduce(apply, page);
};

const refresh = async () => {
    const response = await fetch(source, { cache: "no-store" });

    if (!response.ok) throw new Error(`${source} answered ${response.status}`);

    const recipe = (await response.json()).charts?.[slug];

    if (!recipe) throw new Error(`${source} has no chart named ${slug}`);

    await engine();

    document.querySelector(".frame").srcdoc = draw(recipe);
    document.body.dataset.refreshed = new Date().toISOString();
};

refresh().catch((error) => {
    const note = document.createElement("p");
    const text = "This chart shows the data it was published with: the latest data could not be read.";

    note.className = "stale";
    note.textContent = text;
    note.title = error.message;

    document.body.dataset.refreshed = "snapshot";
    document.body.append(note);

    console.warn(`${text} ${error.message}`);
});
