import { Bus } from "./bus.js";

export class Store extends Bus {
    project = null;
    datasets = [];
    drifted = "";
    active = null;
    schema = [];
    mode = "table";
    column = null;
    chart = { family: null, bindings: {}, aggregate: "sum", theme: "deluxe", title: "" };
    families = [];
    suggestions = [];
    shaping = null;
    samples = [];
    rendered = "";
    info = null;
    usage = null;
    engine = "loading";
    processes = [];
    faults = [];
    effects = [];
    cleaners = [];
    sourceColumns = [];
    processCatalog = { actions: [], operators: [], periods: [], calculations: [] };
    looks = {};
    paints = {};
    pivot = {
        spec: { rows: [], columns: [], values: [], filters: [], totals: true },
        result: null,
        ready: false,
    };
    styles = [];
    windows = [];
    pipeline = { steps: [] };
    scriptFaults = [];
    scriptLogs = [];
    versions = [];
    runs = [];
    replay = null;
    scriptHits = [];
    scriptOutputs = [];
    scriptFolder = "";
    library = [];
    scriptCatalog = { verbs: [], formats: [], example: "" };
    scriptLanguages = [];
    plugins = { folder: "", plugins: [], failures: [] };
    notebook = null;
    cell = 0;
    picked = [];
    running = [];
    queued = [];
    variables = [];
    inspecting = false;
    presence = [];
    sharing = { shared: [], private: [] };
    editing = null;
    focus = null;
    revision = 0;
    history = { undo: false, redo: false };
    keymap = 0;
    tabs = [];
    themes = [];
    board = [];
    boardFilter = [];
    boardRound = 0;
    canvas = { cards: [], links: [], view: { x: 40, y: 40, k: 1 } };
    timeline = null;
    scrub = null;
    travel = null;
    link = { mode: "off", pick: null };
    tool = null;
    brand = null;
    live = { mode: "off", participants: [], follow: true };
    tab = null;
    selection = null;
    tally = null;
    find = { open: false, query: "", count: 0, rows: [], at: -1 };
    loading = null;
    update = null;
    streams = [];

    get dataset() {
        return this.datasets.find((d) => d.id === this.active) ?? null;
    }

    set(patch) {
        Object.assign(this, patch);
        Object.keys(patch).forEach((key) => this.emit(key, this[key]));
        this.emit("change", patch);
    }

    setChart(patch) {
        this.set({ chart: { ...this.chart, ...patch } });
    }
}

export const store = new Store();
