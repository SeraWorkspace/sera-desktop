import { TABLE } from "./table.js";

const DRAWN = /<svg|<canvas|plotly|seraplot|vega/i;
const text = (value) => [value ?? ""].flat().join("");
const always = () => true;

export const CHARTS = [
    ["image/png", "png", "PNG image", true, always],
    ["image/jpeg", "jpg", "JPEG image", true, always],
    ["image/svg+xml", "svg", "SVG drawing", false, always],
    ["text/html", "html", "Interactive HTML", false, (content) => DRAWN.test(content)],
];

export function chart(output) {
    const data = output.data;
    if (!data || TABLE in data) return null;
    const found = CHARTS.find(([mime, , , , drawn]) => mime in data && drawn(text(data[mime])));
    if (!found) return null;
    const [mime, extension, label, binary] = found;
    return { mime, extension, label, binary, content: text(data[mime]) };
}

export function charts(cells) {
    return cells.flatMap((cell, index) =>
        (cell.outputs ?? []).flatMap((output, at) => {
            const found = chart(output);
            return found ? [{ ...found, cell: index, output: at, count: cell.execution_count }] : [];
        }),
    );
}
