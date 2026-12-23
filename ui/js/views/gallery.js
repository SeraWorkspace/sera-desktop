import { h, icon } from "../core/dom.js";
import { previews } from "../engine/previews.js";

const MARGIN = "240px";

const STEPS = {
    ArrowLeft: () => -1,
    ArrowRight: () => 1,
    ArrowUp: (_, columns) => -columns,
    ArrowDown: (_, columns) => columns,
    Home: (at) => -at,
    End: (at, _, count) => count - 1 - at,
};

const scrolled = new Map();

const seen = new IntersectionObserver(
    (entries) =>
        entries
            .filter((entry) => entry.isIntersecting)
            .forEach(({ target }) => {
                seen.unobserve(target);
                target.preview && previews.want(target.preview);
            }),
    { rootMargin: MARGIN },
);

function paint(node) {
    const id = node.dataset.preview;
    const url = previews.picture(id);
    node.replaceChildren(url ? h("img", { src: url, alt: "", draggable: false, decoding: "async" }) : icon(node.glyph));
    node.classList.toggle("drawn", Boolean(url));
    node.classList.toggle("missing", !url && previews.failed(id));
    return Boolean(url) || previews.failed(id);
}

const watch = (node) => paint(node) || seen.observe(node);

previews.on("painted", (id) => document.querySelectorAll(`[data-preview="${CSS.escape(id)}"]`).forEach(paint));
previews.on("open", () => document.querySelectorAll("[data-preview]").forEach(watch));

export function art(preview, glyph) {
    const node = h("span.preview", { dataset: { preview: preview.id }, "aria-hidden": "true" });
    node.preview = preview;
    node.glyph = glyph;
    watch(node);
    return node;
}

export function gallery(name, cards, label) {
    const grid = h("div.families.gallery", { "aria-label": label, dataset: { gallery: name } }, cards);
    grid.addEventListener("scroll", () => scrolled.set(name, grid.scrollTop), { passive: true });
    queueMicrotask(() => grid.isConnected && (grid.scrollTop = scrolled.get(name) ?? 0));
    grid.addEventListener("keydown", (event) => {
        const step = STEPS[event.key];
        const tiles = [...grid.children].filter((node) => !node.hidden && !node.disabled);
        const at = tiles.indexOf(document.activeElement);
        if (!step || at < 0) return;
        const columns = getComputedStyle(grid).gridTemplateColumns.split(" ").filter(Boolean).length || 1;
        const next = tiles[Math.min(tiles.length - 1, Math.max(0, at + step(at, columns, tiles.length)))];
        event.preventDefault();
        next?.focus();
        next?.scrollIntoView({ block: "nearest" });
    });
    previews.open();
    return grid;
}
