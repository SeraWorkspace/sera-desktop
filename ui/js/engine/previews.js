import { Bus } from "../core/bus.js";
import { call, desktop } from "../core/ipc.js";
import { store } from "../core/store.js";
import { Capture } from "./capture.js";
import { catalog } from "./catalog.js";
import { engine } from "./engine.js";
import { words } from "./methods.js";

const JOIN = "~";
const SIZE = 480;
const SETTLE = 160;
const FLUSH = 900;
const LANES = 3;
const PICTURE = /<(svg|canvas)\b/i;
const ROOT = document.documentElement;
const TOKENS = ["--chart-ink", "--bg", "--font"];
const CLEAR = { background: "transparent" };
const CHROME = ["no_title", "no_legend", "no_axes", "no_grid", "no_hover", "no_background"];
const LOOK = {
    side: SIZE / 2,
    pad: 4,
    legible: 2.4,
    budget: 240_000,
    type: "image/webp",
    quality: 0.86,
    css: "*{animation:none!important;transition:none!important}",
    dropped: "script,foreignObject,title,desc,.sp-bg",
    words: "text",
    marks: "path,circle,ellipse,polygon,polyline,line,image,rect",
    chrome: "defs,style,title,desc,script,metadata,.sp-bg",
};

const token = (name) => getComputedStyle(ROOT).getPropertyValue(name).trim();

function drawing(html) {
    if (!html) throw new Error("SeraPlot drew nothing");
    return html;
}

const area = (frame) => parseFloat(frame.style.width) * parseFloat(frame.style.height) || 0;

function panel(html) {
    if (PICTURE.test(html)) return html;
    const frames = [...new DOMParser().parseFromString(html, "text/html").querySelectorAll("iframe[srcdoc]")];
    return frames.sort((a, b) => area(b) - area(a))[0]?.srcdoc ?? html;
}

function attempt(run, fallback) {
    try {
        return run() || fallback;
    } catch {
        return fallback;
    }
}

export class Preview {
    constructor(family, variant) {
        this.family = family;
        this.variant = variant;
        this.id = `${family.id}${JOIN}${variant.key}`;
    }

    get title() {
        return words(this.variant.key);
    }

    kwargs(samples, named = true) {
        const example = this.variant.example;
        const data = Object.keys(example).length ? example : (samples[this.id] ?? {});
        const options = this.family.options({ [this.family.selector]: this.variant.key });
        named || delete options[this.family.selector];
        return {
            ...data,
            ...options,
            ...CLEAR,
            title: "",
            width: SIZE,
            height: SIZE,
        };
    }
}

class Previews extends Bus {
    #shelf = null;
    #samples = {};
    #urls = new Map();
    #failed = new Set();
    #queue = [];
    #queued = new Set();
    #pending = {};
    #timer = 0;
    #lanes = 0;
    #opening = null;
    #theme = "";

    constructor() {
        super();
        const restyled = () => this.theme() === this.#theme || this.reopen();
        store.on("families", () => this.reopen());
        new MutationObserver(restyled).observe(ROOT, { attributes: true, attributeFilter: ["data-theme", "style"] });
        matchMedia("(prefers-color-scheme: dark)").addEventListener("change", restyled);
    }

    get size() {
        return this.#urls.size;
    }

    theme() {
        return [getComputedStyle(ROOT).colorScheme, ...TOKENS.map(token)].join("|");
    }

    open() {
        this.#opening ??= this.load();
        return this.#opening;
    }

    reopen() {
        if (!this.#opening) return;
        this.#opening = null;
        this.open();
    }

    async load() {
        this.#theme = this.theme();
        const version = await engine.version().catch(() => "");
        const opened = desktop()
            ? await call("gallery.open", { engine: version, theme: this.#theme })
            : { shelf: null, tiles: {}, samples: {} };
        if (opened.shelf && opened.shelf === this.#shelf) return;
        this.#urls.forEach((url) => URL.revokeObjectURL(url));
        this.#urls = new Map(Object.entries(opened.tiles).map(([id, svg]) => [id, this.url(svg)]));
        this.#failed.clear();
        this.#queue = [];
        this.#queued.clear();
        this.#shelf = opened.shelf;
        this.#samples = opened.samples;
        this.emit("open");
    }

    async valid(svg) {
        const image = new Image();
        image.src = this.url(svg);
        try {
            await image.decode();
            return svg;
        } finally {
            URL.revokeObjectURL(image.src);
        }
    }

    url(svg) {
        return URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
    }

    picture(id) {
        return this.#urls.get(id);
    }

    failed(id) {
        return this.#failed.has(id);
    }

    want(preview) {
        if (this.#urls.has(preview.id) || this.#failed.has(preview.id) || this.#queued.has(preview.id)) return;
        this.#queued.add(preview.id);
        this.#queue.push(preview);
        while (this.#lanes < LANES) this.lane();
    }

    async lane() {
        this.#lanes++;
        await this.open();
        while (this.#queue.length) {
            const preview = this.#queue.pop();
            this.#queued.delete(preview.id);
            if (this.#urls.has(preview.id)) continue;
            const shelf = this.#shelf;
            const svg = await this.paint(preview)
                .then((drawn) => this.valid(drawn))
                .catch(() => null);
            if (shelf !== this.#shelf) continue;
            svg ? this.adopt(preview.id, svg) : this.#failed.add(preview.id);
            this.emit("painted", preview.id);
        }
        this.#lanes--;
    }

    async paint(preview) {
        const id = preview.family.id;
        const kwargs = (named) => preview.kwargs(this.#samples, named);
        const drawn = await engine
            .render(id, kwargs(true))
            .catch((error) => (desktop() ? catalog.draw(id, kwargs(true), []).then(drawing) : Promise.reject(error)))
            .catch(() => engine.render(id, kwargs(false)));
        const bare = CHROME.reduce((html, name) => attempt(() => engine.apply(html, name, {}), html), panel(drawn));
        const look = { ...LOOK, ink: token("--chart-ink"), ground: token("--bg") };
        return new Capture(bare, {
            width: SIZE,
            height: SIZE,
            format: "preview",
            background: "transparent",
            settle: SETTLE,
            live: true,
            look,
        }).run();
    }

    adopt(id, svg) {
        this.#urls.set(id, this.url(svg));
        if (!this.#shelf) return;
        this.#pending[id] = svg;
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.flush(), FLUSH);
    }

    flush() {
        const tiles = this.#pending;
        this.#pending = {};
        Object.keys(tiles).length && call("gallery.keep", { shelf: this.#shelf, tiles }).catch(() => {});
    }
}

export const previews = new Previews();
