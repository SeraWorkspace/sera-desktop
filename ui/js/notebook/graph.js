const facts = (cell) => cell.metadata?.sera ?? {};
const ran = (cell) => cell.cell_type === "code" && cell.execution_count !== null && cell.execution_count !== undefined;
const overlap = (names, against) => (names ?? []).filter((name) => against.has(name));

export function stale(cells) {
    return new Map(
        cells.map((cell, index) => {
            if (!ran(cell)) return [index, []];
            const reads = new Set(facts(cell).reads ?? []);
            const newer = cells.filter(
                (other) => other !== cell && ran(other) && other.execution_count > cell.execution_count,
            );
            return [index, [...new Set(newer.flatMap((other) => overlap(facts(other).writes, reads)))].sort()];
        }),
    );
}

export function dependents(cells, index, writes) {
    const changed = new Set(writes);
    return cells.flatMap((cell, at) => {
        if (at <= index || !ran(cell) || !overlap(facts(cell).reads, changed).length) return [];
        (facts(cell).writes ?? []).forEach((name) => changed.add(name));
        return [at];
    });
}
