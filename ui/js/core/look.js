const NUMBERS = new Map();
const TOKENS = /yyyy|yy|MMMM|MMM|MM|M|dd|d|HH|H|mm|ss/g;

export class Look {
    constructor({ style = "", decimals = null, grouping = false, currency = "", locale = "", pattern = "" } = {}) {
        this.style = style;
        this.decimals = decimals;
        this.grouping = grouping;
        this.currency = currency;
        this.locale = locale;
        this.pattern = pattern;
    }

    get dated() {
        return this.style === "date" || this.style === "datetime";
    }

    get places() {
        return this.decimals ?? { integer: 0, percent: 1, number: 2, currency: 2, scientific: 2 }[this.style] ?? 2;
    }

    numbers() {
        const key = JSON.stringify(this);
        if (!NUMBERS.has(key)) {
            const places = this.places;
            const options = {
                useGrouping: this.grouping,
                minimumFractionDigits: places,
                maximumFractionDigits: places,
                ...(this.style === "percent" ? { style: "percent" } : {}),
                ...(this.style === "currency" ? { style: "currency", currency: this.currency || "EUR" } : {}),
                ...(this.style === "scientific" ? { notation: "scientific" } : {}),
            };
            NUMBERS.set(key, new Intl.NumberFormat(this.locale || undefined, options));
        }
        return NUMBERS.get(key);
    }

    moment(value) {
        if (typeof value === "number") return new Date(value);
        const text = String(value).trim();
        const iso = /^\d{4}-\d{2}(-\d{2})?$/.test(text) ? `${text.length === 7 ? `${text}-01` : text}T00:00:00Z` : null;
        const parsed = new Date(iso ?? text.replace(" ", "T") + (/[zZ]|[+-]\d\d:?\d\d$/.test(text) ? "" : "Z"));
        return Number.isNaN(parsed.getTime()) ? null : parsed;
    }

    when(date) {
        const pattern = this.pattern || (this.style === "datetime" ? "yyyy-MM-dd HH:mm" : "yyyy-MM-dd");
        const month = (width) =>
            new Intl.DateTimeFormat(this.locale || undefined, { month: width, timeZone: "UTC" }).format(date);
        const pad = (n, size = 2) => String(n).padStart(size, "0");
        const parts = {
            yyyy: () => pad(date.getUTCFullYear(), 4),
            yy: () => pad(date.getUTCFullYear() % 100),
            MMMM: () => month("long"),
            MMM: () => month("short"),
            MM: () => pad(date.getUTCMonth() + 1),
            M: () => String(date.getUTCMonth() + 1),
            dd: () => pad(date.getUTCDate()),
            d: () => String(date.getUTCDate()),
            HH: () => pad(date.getUTCHours()),
            H: () => String(date.getUTCHours()),
            mm: () => pad(date.getUTCMinutes()),
            ss: () => pad(date.getUTCSeconds()),
        };
        return pattern.replace(TOKENS, (token) => parts[token]());
    }

    render(value) {
        if (value === null || value === undefined) return null;
        if (this.dated) {
            const date = this.moment(value);
            return date ? this.when(date) : String(value);
        }
        return typeof value === "number" ? this.numbers().format(value) : String(value);
    }
}
