const NS = "http://www.w3.org/2000/svg";

export function histogram(counts, width = 220, height = 44) {
    const svg = document.createElementNS(NS, "svg");
    svg.setAttribute("viewBox", `0 0 ${width} ${height}`);
    svg.setAttribute("preserveAspectRatio", "none");
    svg.classList.add("spark");
    const peak = Math.max(1, ...counts);
    const slot = width / counts.length;
    counts.forEach((value, i) => {
        const bar = document.createElementNS(NS, "rect");
        const tall = Math.max(value ? 2 : 0, (value / peak) * height);
        bar.setAttribute("x", (i * slot + 0.75).toFixed(2));
        bar.setAttribute("y", (height - tall).toFixed(2));
        bar.setAttribute("width", Math.max(1, slot - 1.5).toFixed(2));
        bar.setAttribute("height", tall.toFixed(2));
        bar.setAttribute("rx", "1.5");
        svg.append(bar);
    });
    return svg;
}
