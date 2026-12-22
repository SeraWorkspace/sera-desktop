const compact = new Intl.NumberFormat(undefined, { notation: "compact", maximumFractionDigits: 1 });
const brief = new Intl.NumberFormat(undefined, { notation: "compact", maximumSignificantDigits: 3 });
const precise = new Intl.NumberFormat(undefined, { maximumFractionDigits: 4 });
const UNITS = ["B", "KiB", "MiB", "GiB"];
const relative = new Intl.RelativeTimeFormat(undefined, { numeric: "auto" });
const SPANS = [
    ["year", 31536000000],
    ["month", 2592000000],
    ["week", 604800000],
    ["day", 86400000],
    ["hour", 3600000],
    ["minute", 60000],
];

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

const FIXED = new Map();
const PLACES = 4;

export function decimals(value) {
    if (Number.isInteger(value)) return 0;
    const [digits, exponent] = String(value).split("e");
    return Math.max(0, Math.min(PLACES, (digits.split(".")[1]?.length ?? 0) - Number(exponent ?? 0)));
}

export function fixed(value, places) {
    FIXED.has(places) ||
        FIXED.set(
            places,
            new Intl.NumberFormat(undefined, { minimumFractionDigits: places, maximumFractionDigits: places }),
        );
    return FIXED.get(places).format(value);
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

export function ago(at, now = Date.now()) {
    const span = SPANS.find(([, size]) => Math.abs(now - at) >= size);
    return span ? relative.format(-Math.round((now - at) / span[1]), span[0]) : "just now";
}
