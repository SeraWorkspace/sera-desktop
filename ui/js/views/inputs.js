import { h } from "../core/dom.js";

const HEX = /^#([\da-f]{3}|[\da-f]{6}|[\da-f]{8})$/i;

let lists = 0;

function swatch(text) {
    if (!HEX.test(text ?? "")) return "#000000";
    const digits = text.slice(1);
    return digits.length === 3 ? `#${[...digits].map((digit) => digit + digit).join("")}` : `#${digits.slice(0, 6)}`;
}

function text(param, value, { label, placeholder, hints = [], onchange }) {
    const id = hints.length ? `input-hints-${++lists}` : undefined;
    const input = h("input", {
        type: param.input === "number" ? "number" : "text",
        step: param.input === "number" ? "any" : undefined,
        value: param.show(value),
        placeholder,
        list: id,
        spellcheck: "false",
        "aria-label": label,
        oninput: (e) => onchange(e.target.value),
    });
    return id
        ? [
              input,
              h(
                  "datalist",
                  { id },
                  hints.map((hint) => h("option", { value: hint })),
              ),
          ]
        : input;
}

const INPUTS = new Map([
    [
        "checkbox",
        (param, value, { label, onchange }) =>
            h("input", {
                type: "checkbox",
                checked: Boolean(value),
                "aria-label": label,
                onchange: (e) => {
                    e.target.blur();
                    onchange(e.target.checked);
                },
            }),
    ],
    [
        "select",
        (param, value, { label, placeholder, onchange }) =>
            h(
                "select",
                { "aria-label": label, onchange: (e) => onchange(e.target.value) },
                h("option", { value: "" }, placeholder ? `Default · ${placeholder}` : "Default"),
                [...new Set([...param.choices, ...(value ? [value] : [])])].map((choice) =>
                    h("option", { value: choice, selected: choice === value }, choice),
                ),
            ),
    ],
    [
        "color",
        (param, value, options) => {
            const shown = HEX.test(value ?? "") ? value : options.placeholder;
            const picker = h("input", {
                type: "color",
                value: swatch(shown),
                title: "Pick a color",
                "aria-label": `${options.label} swatch`,
                oninput: (e) => {
                    [field].flat()[0].value = e.target.value;
                    options.onchange(e.target.value);
                },
            });
            const field = text(param, value, {
                ...options,
                onchange: (raw) => {
                    HEX.test(raw) && (picker.value = swatch(raw));
                    options.onchange(raw);
                },
            });
            return h("span.input-color", {}, picker, field);
        },
    ],
    [
        "colors",
        (param, value, options) => {
            const field = text(param, value, options);
            const entry = [field].flat()[0];
            const swatches = h("span.input-swatches");
            const colors = () => param.show(param.parse(entry.value)).split(", ").filter(Boolean);
            const paint = () =>
                swatches.replaceChildren(
                    ...colors().map((color, at) =>
                        h("input", {
                            type: "color",
                            value: swatch(color),
                            title: "Pick a color",
                            "aria-label": `${options.label} ${at + 1}`,
                            oninput: (e) => {
                                entry.value = colors()
                                    .map((c, i) => (i === at ? e.target.value : c))
                                    .join(", ");
                                options.onchange(entry.value);
                            },
                        }),
                    ),
                );
            entry.addEventListener("input", paint);
            paint();
            return h("span.input-color.input-palette", {}, field, swatches);
        },
    ],
]);

export function input(param, value, options) {
    return (INPUTS.get(param.input) ?? text)(param, value, options);
}
