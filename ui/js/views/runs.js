import { h, icon } from "../core/dom.js";
import { count } from "../core/format.js";
import { store } from "../core/store.js";
import { runs } from "../commands/runs.js";
import { View } from "./view.js";

const when = (ms) => new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
const shape = ({ rows, columns }) => `${count(rows)} × ${columns}`;
const many = (value, one, other) => `${count(value)} ${value === 1 ? one : other}`;

export class Drift {
    constructor(kind, describe) {
        this.kind = kind;
        this.describe = describe;
    }
}

const DRIFTS = new Map(
    [
        new Drift("data", () => "The data changed since this run"),
        new Drift("shape", (d) => `The result went from ${shape(d.before)} to ${shape(d.after)}`),
        new Drift("result", () => "The result holds different values"),
        new Drift("component", (d) =>
            d.before && d.after
                ? `${d.name}: ${d.before} → ${d.after}`
                : d.after
                  ? `${d.name} ${d.after} is new`
                  : `${d.name} ${d.before} is gone`,
        ),
    ].map((drift) => [drift.kind, drift]),
);

export class RunsPanel extends View {
    constructor(root) {
        super(root, ["active", "runs", "replay", "live"]);
        this.name = h("input.run-name", {
            placeholder: "Name this run",
            "aria-label": "Run name",
            onkeydown: (e) => e.key === "Enter" && this.take(),
        });
    }

    async take() {
        await runs.take(this.name.value);
        this.name.value = "";
    }

    verdict(run) {
        const replay = store.replay;
        if (replay?.run !== run.id) return null;
        if (replay.busy) return h("p.run-verdict", { role: "status" }, "Replaying…");
        const lines = [
            ...replay.drifts.map((drift) => DRIFTS.get(drift.kind)?.describe(drift) ?? drift.kind),
            ...replay.faults.map((fault) => `Error: ${fault}`),
        ];
        return h(
            "div.run-verdict",
            { role: "status", className: `run-verdict ${replay.same ? "same" : "drifted"}` },
            h(
                "strong",
                {},
                replay.same ? `Reproduced: same data, same steps, same ${shape(replay)} result` : "Not reproduced",
            ),
            lines.length > 0 &&
                h(
                    "ul",
                    {},
                    lines.map((line) => h("li", {}, line)),
                ),
        );
    }

    environment(run) {
        return h(
            "details.run-environment",
            {},
            h("summary", {}, "Environment"),
            h(
                "dl",
                {},
                Object.entries(run.environment).flatMap(([name, version]) => [h("dt", {}, name), h("dd", {}, version)]),
                h("dt", {}, "Data fingerprint"),
                h("dd", {}, run.data),
                h("dt", {}, "Result fingerprint"),
                h("dd", {}, run.result),
            ),
        );
    }

    item(run) {
        const editor = store.live.mode !== "guest";
        return h(
            "li.run",
            {},
            h(
                "div.run-head",
                {},
                h(
                    "div.run-text",
                    {},
                    h("strong", {}, run.label),
                    h(
                        "span",
                        {},
                        `${when(run.taken)} · ${shape(run)} · ${many(run.scripts, "script", "scripts")} · ${many(run.processes, "process", "processes")}`,
                    ),
                ),
                h(
                    "div.run-actions",
                    {},
                    h(
                        "button.link",
                        {
                            type: "button",
                            title: "Run the recorded steps again on the data as it is now and compare",
                            onclick: () => runs.compare(run),
                        },
                        "Replay",
                    ),
                    editor &&
                        h(
                            "button.link",
                            {
                                type: "button",
                                title: "Replace the scripts and processes with the ones of this run",
                                onclick: () => runs.use(run),
                            },
                            "Use steps",
                        ),
                    editor &&
                        h(
                            "button.icon-button",
                            {
                                title: "Remove",
                                "aria-label": `Remove ${run.label}`,
                                onclick: () => runs.remove(run),
                            },
                            icon("x"),
                        ),
                ),
            ),
            this.verdict(run),
            this.environment(run),
        );
    }

    render() {
        if (store.active === null) {
            this.fill(h("p.empty", {}, "Open a dataset to record reproducible runs of it."));
            return;
        }
        this.fill(
            store.live.mode !== "guest" &&
                h(
                    "div.run-save",
                    {},
                    this.name,
                    h("button.tool", { type: "button", onclick: () => this.take() }, icon("plus"), "Record run"),
                ),
            store.runs.length
                ? h(
                      "ul.runs",
                      {},
                      store.runs.map((run) => this.item(run)),
                  )
                : h(
                      "p.empty",
                      {},
                      "No run yet. A run records a fingerprint of the data, the scripts and processes, the versions of the engine and plugins, and a fingerprint of the result, so you can replay it later.",
                  ),
        );
    }
}
