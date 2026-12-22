const compact = new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 1 });
const brief = new Intl.NumberFormat(undefined, { notation: "compact", maximumSignificantDigits: 3 });
const precise = new Intl.NumberFormat(undefined, { maximumFractionDigits: 4 });
const UNITS = ["B", "KiB", "MiB", "GiB"];

export const KINDS = {
    numeric: { glyph: "#", label: "number", width: 140 },
    categorical: { glyph: "Aa", label: "text", width: 180 },
    date: { glyph: "◷", label: "date", width: 170 },
    empty: { glyph: "∅", label: "empty", width: 120 },
};

export function number(value) {
    if (value === null || value === undefined) return "—";
    return Math.abs(value) >= 1e5 ? compact.format(value) : precise.format(value);
}

export function short(value) {
    return brief.format(value);
}

export function plural(value, word) {
    return `${count(value)} ${word}${value === 1 ? "" : "s"}`;
}

export function count(value) {
    return value.toLocaleString();
}

export function bytes(value) {
    let unit = 0;
    while (value >= 1024 && unit < UNITS.length - 1) {
        value /= 1024;
        unit++;
    }
    return `${value.toFixed(unit ? 1 : 0)} ${UNITS[unit]}`;
}
