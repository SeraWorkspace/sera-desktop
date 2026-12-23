import { h } from "../core/dom.js";
import { bytes, count, number } from "../core/format.js";
import { store } from "../core/store.js";
import { loading } from "../commands/loading.js";
import { commands } from "../commands/registry.js";
import { catalog } from "../engine/catalog.js";
import { View } from "./view.js";

const UPDATES = new Map([
    ["available", (release) => `Update ${release.version} available`],
    ["downloading", (release) => `Downloading ${release.version}`],
    ["ready", (release) => `Restart to update to ${release.version}`],
]);

const ENGINE = { loading: "Loading engine", ready: "Engine ready", missing: "Engine missing" };

export class StatusBar extends View {
    constructor(root) {
        super(root, [
            "active",
            "datasets",
            "info",
            "engine",
            "families",
            "project",
            "live",
            "loading",
            "update",
            "streams",
            "tally",
        ]);
    }

    live() {
        const live = store.live;
        const guests = (live.participants ?? []).length - 1;
        if (live.mode === "host")
            return h("span.live", { title: live.code }, `Hosting · ${guests} guest${guests === 1 ? "" : "s"}`);
        return live.mode === "guest" && h("span.live", { title: live.address }, `In ${live.host}'s session`);
    }

    update() {
        const status = store.update;
        const release = status?.release;
        const shown = UPDATES.get(status?.stage);
        return (
            release &&
            shown &&
            h(
                `button.link.update-pill.${status.stage}`,
                { type: "button", title: "Open Updates", onclick: () => commands.run("help.updates") },
                shown(release),
            )
        );
    }

    stream() {
        const stream = store.streams.find((s) => s.dataset === store.active);
        if (!stream) return null;
        return h(
            `span.stream${stream.running ? ".running" : ""}`,
            { title: stream.error ?? stream.target },
            `${stream.running ? "Live" : "Stopped"} · ${count(stream.lines)} lines`,
        );
    }

    tally() {
        const tally = store.tally;
        if (!tally) return null;
        const parts = [
            ["Count", count(tally.count)],
            ...(tally.numbers
                ? [
                      ["Sum", number(tally.sum)],
                      ["Average", number(tally.mean)],
                      ["Min", number(tally.min)],
                      ["Max", number(tally.max)],
                  ]
                : []),
        ];
        return h(
            "span.tally",
            {
                role: "status",
                "aria-live": "polite",
                title: `${count(tally.numbers)} numbers in ${count(tally.cells)} cells`,
            },
            parts.map(([label, value]) => h("span", {}, h("small", {}, label), value)),
        );
    }

    progress() {
        const state = store.loading;
        if (!state) return null;
        const percent = state.total ? Math.floor((100 * state.read) / state.total) : 0;
        return h(
            "span.opening",
            { role: "status", "aria-live": "polite" },
            h("progress", { max: 100, value: percent, "aria-label": `Opening ${state.name}` }),
            `Opening ${state.name} · ${percent}%${state.total ? ` of ${bytes(state.total)}` : ""}`,
            h("button.link", { type: "button", onclick: () => loading.cancel() }, "Cancel"),
        );
    }

    render() {
        const dataset = store.dataset;
        const info = store.info;
        this.fill(
            store.project && h("span", { title: store.project.path, translate: "no" }, store.project.name),
            dataset && h("span", { translate: "no" }, dataset.name),
            dataset &&
                h(
                    "span.dim",
                    {},
                    `${count(dataset.rows)}${dataset.rows === dataset.sourceRows ? "" : ` of ${count(dataset.sourceRows)}`} rows · ${dataset.columns} columns · ${bytes(dataset.bytes)}`,
                ),
            dataset?.processes > 0 &&
                h("span.dim", {}, `${dataset.processes} active process${dataset.processes > 1 ? "es" : ""}`),
            this.stream(),
            this.progress(),
            h("div.spacer"),
            this.tally(),
            this.live(),
            this.update(),
            info && h("span.dim", { title: `Available: ${info.kernels.join(", ")}` }, `${info.kernel} kernel`),
            h(
                `button.engine.${store.engine}`,
                {
                    type: "button",
                    title: `${ENGINE[store.engine]} · charts from ${catalog.title}`,
                    onclick: () => commands.run("chart.library"),
                },
                catalog.title || ENGINE[store.engine],
            ),
            info && h("span.dim", {}, `v${info.version}`),
        );
    }
}
