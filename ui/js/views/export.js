import { call, dialog } from "../core/ipc.js";
import { bytes } from "../core/format.js";
import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { exporters } from "../engine/exporters.js";
import { draw } from "../engine/families.js";
import { preferences } from "../layout/preferences.js";
import { toasts } from "./toast.js";

const SCALES = [1, 2, 3, 4];
const LIMIT = [160, 8000];

const STEP = 10;
const clamp = (value, fallback) =>
    Math.min(LIMIT[1], Math.max(LIMIT[0], Math.round((Number(value) || fallback) / STEP) * STEP));

export class ExportDialog {
    constructor(root) {
        this.root = root;
        this.format = h(
            "select",
            { onchange: () => this.sync() },
            exporters.all().map((exporter) => h("option", { value: exporter.id }, exporter.title)),
        );
        this.width = h("input", {
            type: "number",
            min: LIMIT[0],
            max: LIMIT[1],
            step: STEP,
            oninput: () => this.sync(),
        });
        this.height = h("input", {
            type: "number",
            min: LIMIT[0],
            max: LIMIT[1],
            step: STEP,
            oninput: () => this.sync(),
        });
        this.scale = h(
            "select",
            { onchange: () => this.sync() },
            SCALES.map((scale) => h("option", { value: scale }, `${scale}×`)),
        );
        this.scaled = h("label.field", {}, h("span", {}, "scale"), this.scale);
        this.result = h("p.export-result");
        this.save = h("button.tool.primary", { type: "submit" }, "Export");
        this.dialog = h(
            "form.dialog",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": "Export chart",
                onsubmit: (e) => (e.preventDefault(), this.run()),
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, "Export chart"),
            h("label.field", {}, h("span", {}, "format"), this.format),
            h(
                "div.export-size",
                {},
                h("label.field", {}, h("span", {}, "width"), this.width),
                h("label.field", {}, h("span", {}, "height"), this.height),
                this.scaled,
            ),
            this.result,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                this.save,
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    open() {
        const stage = document.querySelector(".chart-stage");
        const last = preferences.get("export", {});
        this.format.value = exporters.has(last.format) ? last.format : "png";
        this.width.value = clamp(last.width, stage?.clientWidth || 960);
        this.height.value = clamp(last.height, stage?.clientHeight || 600);
        this.scale.value = SCALES.includes(last.scale) ? last.scale : 2;
        this.root.hidden = false;
        this.sync();
        this.format.focus();
    }

    close() {
        this.root.hidden = true;
    }

    get exporter() {
        return exporters.get(this.format.value);
    }

    get size() {
        return {
            width: clamp(this.width.value, 960),
            height: clamp(this.height.value, 600),
            scale: Number(this.scale.value),
        };
    }

    sync() {
        this.scaled.hidden = !this.exporter.raster;
        const { width, height, scale } = this.size;
        this.result.textContent = this.exporter.raster
            ? `${width * scale} × ${height * scale} px`
            : `${width} × ${height}`;
    }

    async run() {
        const exporter = this.exporter;
        const size = this.size;
        preferences.set("export", { format: exporter.id, ...size });
        const name = (store.chart.title || store.dataset?.name || "chart").replace(/\.\w+$/, "");
        const path = await dialog().save({
            defaultPath: `${name}.${exporter.extension}`,
            filters: [{ name: exporter.title, extensions: [exporter.extension] }],
        });
        if (!path) return;
        this.save.disabled = true;
        try {
            const payload = await exporter.produce(await draw(size.width, size.height), size);
            const saved = await call(exporter.endpoint, { path, ...payload });
            this.close();
            toasts.show(`Saved ${saved.path} · ${bytes(saved.bytes)}`);
        } catch (error) {
            toasts.error(error);
        } finally {
            this.save.disabled = false;
        }
    }
}
