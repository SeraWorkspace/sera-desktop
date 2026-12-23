import { h, icon } from "../core/dom.js";
import { bytes, count } from "../core/format.js";
import { seconds } from "./board.js";

const CONTROLS = [
    ["continue", "play", "Continue", "Run until the next pause"],
    ["step", "arrow-right", "Step", "Run this operation and pause before the next one"],
    ["finish", "check", "Finish", "Ignore the pauses and run to the end"],
    ["stop", "stop", "Stop", "Stop the run here"],
];

const signed = (value) => (value > 0 ? `+${count(value)}` : value < 0 ? `−${count(-value)}` : "±0");
const missing = (table) => (table?.columns ?? []).reduce((sum, column) => sum + column.nulls, 0);

const change = (before, after, show = count) => {
    if (after === undefined || after === null) return "–";
    if (before === undefined || before === null || before === after) return show(after);
    return `${show(before)} → ${show(after)}`;
};

export function preview(table) {
    const columns = table.columns ?? [];
    return h(
        "div.flow-table",
        {},
        h(
            "table",
            {},
            h(
                "thead",
                {},
                h(
                    "tr",
                    {},
                    columns.map((c) => h("th", { title: c.dtype }, h("span", {}, c.name), h("em", {}, c.dtype))),
                ),
            ),
            h(
                "tbody",
                {},
                (table.head ?? []).map((row) =>
                    h(
                        "tr",
                        {},
                        row.map((cell) => h("td", { className: cell === null ? "empty" : "" }, cell ?? "NaN")),
                    ),
                ),
            ),
        ),
    );
}

export class Inspector {
    constructor(handlers) {
        this.handlers = handlers;
        this.root = h("aside.flow-inspector", { "aria-label": "Operation details" });
    }

    show(graph, id, look) {
        const node = graph?.nodes.find((n) => n.id === id) ?? graph?.byId.get(id);
        if (!node) {
            this.root.replaceChildren(
                h(
                    "div.flow-empty",
                    {},
                    h("strong", {}, "Pick an operation"),
                    h(
                        "p",
                        {},
                        "Run the script, then click a block to see its data before and after, its time and its memory.",
                    ),
                ),
            );
            return;
        }
        const kind = graph.kind(node);
        const before = node.role === "group" ? null : graph.before(node);
        const after = node.table;
        this.root.replaceChildren(
            ...[
                this.head(node, kind, look),
                look.paused?.paused === node.id && this.paused(look.paused),
                node.code && this.code(node),
                this.numbers(node, before, after),
                this.flags(graph.flags.get(node.id) ?? []),
                node.error && h("pre.flow-error", {}, `${node.error.name}: ${node.error.message}`),
                after && before && this.schema(before, after),
                after &&
                    h(
                        "section.flow-section",
                        {},
                        h("h4", {}, `Data after · first ${after.head?.length ?? 0} rows`),
                        preview(after),
                    ),
                !after && node.output && this.value(node.output),
                this.lineage(graph, node),
                node.role !== "group" && this.note(node, look),
                this.actions(node, look),
            ].filter(Boolean),
        );
    }

    head(node, kind, look) {
        const label = h("input.flow-rename", {
            value: look.labels?.[node.id] || node.label || node.id,
            "aria-label": "Name of the block",
            title: "Rename this block, it stays named for this file",
            onchange: () => this.handlers.label(node.id, label.value.trim() === node.label ? "" : label.value.trim()),
        });
        return h(
            "header.flow-inspect-head",
            {},
            h("span.flow-kind", { className: `flow-kind kind-${kind.id}` }, icon(kind.icon), kind.label),
            label,
            node.file &&
                h(
                    "p.flow-lines",
                    {},
                    [node.file, node.line && `line ${node.line}`, node.function && `in ${node.function}()`]
                        .filter(Boolean)
                        .join(" · "),
                ),
        );
    }

    paused(state) {
        return h(
            "section.flow-paused",
            {},
            h("strong", {}, "Paused before this operation"),
            h(
                "div.flow-controls",
                {},
                CONTROLS.map(([word, glyph, title, hint]) =>
                    h(
                        "button.tool",
                        { type: "button", title: hint, onclick: () => this.handlers.control(word) },
                        icon(glyph),
                        title,
                    ),
                ),
            ),
            ...(state.inputs ?? []).map((input) =>
                h(
                    "section.flow-section",
                    {},
                    h(
                        "h4",
                        {},
                        `Input · ${input.type}${input.rows !== undefined ? ` · ${count(input.rows)} rows` : ""}`,
                    ),
                    input.columns ? preview(input) : h("p.flow-value", {}, String(input.value ?? input.type)),
                ),
            ),
        );
    }

    code(node) {
        return h("pre.flow-snippet", {}, node.code);
    }

    numbers(node, before, after) {
        const rows = [
            ["Time", node.cached ? "reused from the last run" : node.calls ? seconds(node.elapsed ?? 0) : "–"],
            node.calls > 1 && ["Calls", `${count(node.calls)} · ${seconds((node.elapsed ?? 0) / node.calls)} each`],
            ["Peak memory", node.peak ? bytes(node.peak) : "–"],
            after && [
                "Rows",
                before ? `${change(before.rows, after.rows)} (${signed(after.rows - before.rows)})` : count(after.rows),
            ],
            after && [
                "Columns",
                before ? `${change(before.columns.length, after.columns.length)}` : count(after.columns.length),
            ],
            after && ["Missing values", change(before ? missing(before) : null, missing(after))],
            after?.duplicates !== undefined &&
                after?.duplicates !== null && ["Duplicate rows", change(before?.duplicates, after.duplicates)],
            after && ["Size", bytes(after.bytes ?? 0)],
        ].filter(Boolean);
        return h(
            "dl.flow-numbers",
            {},
            rows.flatMap(([term, value]) => [h("dt", {}, term), h("dd", {}, value)]),
        );
    }

    flags(flags) {
        if (!flags.length) return null;
        return h(
            "ul.flow-flags",
            {},
            flags.map((flag) =>
                h("li", { className: flag.probe }, h("strong", {}, flag.title), h("span", {}, flag.text)),
            ),
        );
    }

    schema(before, after) {
        const names = [...new Set([...before.columns.map((c) => c.name), ...after.columns.map((c) => c.name)])];
        const rows = names.map((name) => {
            const was = before.columns.find((c) => c.name === name);
            const now = after.columns.find((c) => c.name === name);
            const state = !was
                ? "added"
                : !now
                  ? "removed"
                  : was.dtype !== now.dtype
                    ? "retyped"
                    : was.nulls !== now.nulls || was.infinite !== now.infinite
                      ? "changed"
                      : "same";
            return { name, was, now, state };
        });
        const changed = rows.filter((row) => row.state !== "same");
        return h(
            "section.flow-section",
            {},
            h("h4", {}, `Schema · ${changed.length ? `${changed.length} changed` : "unchanged"}`),
            h(
                "table.flow-schema",
                {},
                h(
                    "thead",
                    {},
                    h(
                        "tr",
                        {},
                        ["Column", "Type", "Missing", "∞"].map((title) => h("th", {}, title)),
                    ),
                ),
                h(
                    "tbody",
                    {},
                    rows.map(({ name, was, now, state }) =>
                        h(
                            "tr",
                            { className: state },
                            h("td", {}, name),
                            h("td", {}, change(was?.dtype, now?.dtype ?? (was ? "removed" : undefined), String)),
                            h("td", {}, change(was?.nulls, now?.nulls)),
                            h("td", {}, change(was?.infinite, now?.infinite)),
                        ),
                    ),
                ),
            ),
        );
    }

    value(output) {
        const parts = [
            output.type,
            output.size !== undefined && `${count(output.size)} items`,
            output.groups !== undefined && `${count(output.groups)} groups`,
        ];
        return h(
            "section.flow-section",
            {},
            h("h4", {}, "Result"),
            h("p.flow-value", {}, parts.filter(Boolean).join(" · ")),
            output.value !== undefined && h("pre.flow-snippet", {}, String(output.value)),
        );
    }

    lineage(graph, node) {
        const link = (id) => {
            const other = graph.nodes.find((n) => n.id === id);
            return (
                other && h("button.link", { type: "button", onclick: () => this.handlers.pick(id) }, other.label ?? id)
            );
        };
        const inputs = (graph.into.get(node.id) ?? []).map((edge) => link(edge.from)).filter(Boolean);
        const outputs = graph.consumers(node.id).map(link).filter(Boolean);
        if (!inputs.length && !outputs.length) return null;
        return h(
            "dl.flow-lineage",
            {},
            inputs.length && [h("dt", {}, "Reads"), h("dd", {}, inputs)],
            outputs.length && [h("dt", {}, "Feeds"), h("dd", {}, outputs)],
        );
    }

    note(node, look) {
        const field = h("textarea.flow-note", {
            rows: 2,
            placeholder: "Add a note to this block…",
            value: look.notes?.[node.id] ?? "",
            "aria-label": "Note",
            onchange: () => this.handlers.note(node.id, field.value.trim()),
        });
        return field;
    }

    actions(node, look) {
        const statement = node.during ?? node.statement;
        const breaking = look.breaks?.has(node.id);
        return h(
            "div.flow-actions",
            {},
            node.role === "group" &&
                h(
                    "button.tool",
                    { type: "button", onclick: () => this.handlers.fold(node.id.slice("group:".length)) },
                    icon("chevron"),
                    "Expand",
                ),
            node.role !== "group" &&
                node.role !== "source" &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        "aria-pressed": String(Boolean(breaking)),
                        onclick: () => this.handlers.breakpoint(node.id),
                    },
                    h("i.flow-break-dot"),
                    breaking ? "Remove pause" : "Pause here",
                ),
            Number.isInteger(statement) &&
                h(
                    "button.tool",
                    {
                        type: "button",
                        title: "Reuse what comes before this statement and run it and the rest again",
                        onclick: () => this.handlers.run(statement),
                    },
                    icon("play"),
                    "Run from here",
                ),
        );
    }
}
