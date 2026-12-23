import { h } from "../core/dom.js";
import { Look } from "../core/look.js";
import { store } from "../core/store.js";
import { looks } from "../commands/looks.js";

const LOCALES = [
    ["", "App language"],
    ["en-US", "English (US)"],
    ["en-GB", "English (UK)"],
    ["fr-FR", "Français"],
    ["de-DE", "Deutsch"],
    ["es-ES", "Español"],
    ["it-IT", "Italiano"],
    ["pt-BR", "Português (Brasil)"],
    ["ja-JP", "日本語"],
];

const SAMPLES = { numeric: 1234567.891, date: Date.UTC(2025, 2, 31, 14, 5) };

function field(label, control) {
    return h("label.field", {}, h("span", {}, label), control);
}

function options(list, value) {
    return list.map(([id, text]) => h("option", { value: id, selected: id === value }, text));
}

export function lookPanel() {
    const column = store.schema.find((c) => c.name === store.column);
    if (!column || column.kind === "categorical") return [];
    const dated = column.kind === "date";
    const current = looks.of(column.name);
    const styles = store.styles.filter((s) => s.dated === dated);
    const change = (patch) => {
        const next = { ...(current ?? new Look({ style: styles[0]?.id, grouping: !dated })), ...patch };
        looks.set(column.name, next.style ? next : null).catch(() => {});
    };
    const numberFields = current &&
        !dated && [
            field(
                "Decimals",
                h("input", {
                    type: "number",
                    min: 0,
                    max: 10,
                    value: current.places,
                    onchange: (e) => change({ decimals: Math.min(10, Math.max(0, Number(e.target.value) || 0)) }),
                }),
            ),
            field(
                "Thousands separator",
                h("input", {
                    type: "checkbox",
                    checked: current.grouping,
                    onchange: (e) => change({ grouping: e.target.checked }),
                }),
            ),
            current.style === "currency" &&
                field(
                    "Currency",
                    h("input", {
                        value: current.currency || "EUR",
                        maxLength: 3,
                        onchange: (e) => change({ currency: e.target.value.trim().toUpperCase() }),
                    }),
                ),
        ];
    return [
        h("div.section-title", {}, `Format of ${column.name}`),
        h(
            "div.fields",
            {},
            field(
                "Show as",
                h(
                    "select",
                    {
                        onchange: (e) =>
                            e.target.value ? change({ style: e.target.value }) : looks.set(column.name, null),
                    },
                    options([["", "As read"], ...styles.map((s) => [s.id, s.title])], current?.style ?? ""),
                ),
            ),
            numberFields,
            current &&
                dated &&
                field(
                    "Pattern",
                    h("input", {
                        value: current.pattern,
                        placeholder: current.style === "datetime" ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd",
                        onchange: (e) => change({ pattern: e.target.value.trim() }),
                    }),
                ),
            current &&
                field(
                    "Locale",
                    h(
                        "select",
                        { onchange: (e) => change({ locale: e.target.value }) },
                        options(LOCALES, current.locale),
                    ),
                ),
            current && h("p.look-sample", {}, `Example: ${current.render(dated ? SAMPLES.date : SAMPLES.numeric)}`),
        ),
    ];
}
