import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { crafter } from "../engine/craft.js";
import { commands } from "./registry.js";

export const PICK = `<script>addEventListener("click",(e)=>{const n=e.target.closest("[data-lbl]");n&&parent.postMessage({sera:"pick",label:n.getAttribute("data-lbl"),index:Number(n.getAttribute("data-idx")??-1)},"*")},true)</script>`;

const NOTE = "#e11d48";

export class Tool {
    constructor(id, title, glyph) {
        this.id = id;
        this.title = title;
        this.glyph = glyph;
    }

    get mode() {
        return false;
    }

    get label() {
        return "";
    }

    on() {
        return false;
    }

    run() {}

    pick() {}
}

export class MethodTool extends Tool {
    constructor(id, title, glyph, method) {
        super(id, title, glyph);
        this.method = method;
    }

    on() {
        return (store.chart.methods ?? []).some((call) => call.name === this.method && call.enabled !== false);
    }

    run() {
        const methods = (store.chart.methods ?? []).filter((call) => call.name !== this.method);
        store.setChart({ methods: this.on() ? methods : [...methods, { name: this.method, args: {}, enabled: true }] });
    }
}

export class ModeTool extends Tool {
    get mode() {
        return true;
    }

    get hint() {
        return "";
    }

    get asks() {
        return false;
    }

    on() {
        return store.tool === this.id;
    }

    run() {
        store.set({ tool: this.on() ? null : this.id });
    }
}

export class SelectTool extends ModeTool {
    get hint() {
        return "Click a bar, a slice or a point to select it, click it again to clear.";
    }

    pick({ label }) {
        store.setChart({ focus: store.chart.focus === label ? undefined : label });
    }
}

export class AnnotateTool extends ModeTool {
    get hint() {
        return "Click a bar, a slice or a point, then type the note.";
    }

    get asks() {
        return true;
    }

    note({ index }, text) {
        const call = { name: "callout", args: { index, text, color: NOTE }, enabled: true };
        index >= 0 && text && store.setChart({ methods: [...(store.chart.methods ?? []), call] });
    }
}

export class CraftTool extends ModeTool {
    run() {
        super.run();
        this.on() && crafter.load();
    }
}

export class ExportTool extends Tool {
    constructor(id, title, glyph, format) {
        super(id, title, glyph);
        this.format = format;
    }

    get label() {
        return this.format.toUpperCase();
    }

    run(view) {
        view.exporter?.open(this.format);
    }
}

export class CommandTool extends Tool {
    constructor(id, title, glyph, command, label) {
        super(id, title, glyph);
        this.command = command;
        this.text = label;
    }

    get label() {
        return this.text;
    }

    run() {
        commands.run(this.command);
    }
}

export const tools = new Registry();

tools.register(new MethodTool("zoom", "Zoom and pan with the wheel and drag", "zoom-in", "zoom"));
tools.register(new SelectTool("select", "Select an element", "pointer"));
tools.register(new AnnotateTool("annotate", "Annotate an element", "note"));
tools.register(new CraftTool("craft", "Craft the chart: select an element and edit it in place", "craft"));
tools.register(new CommandTool("code", "Chart as Python code…", "code", "chart.code", "Python"));
["svg", "png", "html"].forEach((format) =>
    tools.register(new ExportTool(`export-${format}`, `Export as ${format.toUpperCase()}…`, "download", format)),
);
