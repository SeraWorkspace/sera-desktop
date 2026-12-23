const MAGIC = /^\s*[%!]/;
const CELL_MAGIC = /^\s*%%/;
const HEADING = /^\s*#{1,6}\s+(.+?)\s*$/m;

const text = (source) => [source ?? ""].flat().join("");

export function notebook(cells) {
    let title = null;
    let count = 0;
    const parts = [];
    cells.forEach((cell) => {
        const source = text(cell.source);
        if (cell.cell_type === "markdown") {
            title = source.match(HEADING)?.[1] ?? title;
            return;
        }
        if (cell.cell_type !== "code" || CELL_MAGIC.test(source)) return;
        count += 1;
        const lines = source.split("\n").filter((line) => !MAGIC.test(line));
        if (!lines.some((line) => line.trim())) return;
        parts.push(`# %% ${title ?? `Cell ${count}`}\n${lines.join("\n")}`);
        title = null;
    });
    return `${parts.join("\n\n")}\n`;
}

export const folder = (path) => String(path ?? "").replace(/[\\/][^\\/]*$/, "");
