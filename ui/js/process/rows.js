const LIMIT = 1_000_000;

export function format(rows) {
    const sorted = [...new Set(rows)].sort((a, b) => a - b);
    const spans = [];
    sorted.forEach((row) => {
        const last = spans.at(-1);
        last && row === last[1] + 1 ? (last[1] = row) : spans.push([row, row]);
    });
    return spans.map(([a, b]) => (a === b ? `${a + 1}` : `${a + 1}-${b + 1}`)).join(", ");
}

export function parse(text) {
    const rows = new Set();
    text.split(/[,;\s]+/)
        .filter(Boolean)
        .forEach((part) => {
            const [from, to = from] = part.split("-").map((n) => Number.parseInt(n, 10));
            if (!Number.isFinite(from) || !Number.isFinite(to)) return;
            const [low, high] = from <= to ? [from, to] : [to, from];
            for (let row = Math.max(1, low); row <= high && rows.size < LIMIT; row++) rows.add(row - 1);
        });
    return [...rows].sort((a, b) => a - b);
}
