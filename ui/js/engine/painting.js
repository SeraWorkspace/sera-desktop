import { Registry } from "../core/registry.js";

const percent = (value) => `${Math.round(Math.max(0, Math.min(1, value)) * 1000) / 10}%`;

export class Painting {
    constructor(id, apply) {
        this.id = id;
        this.apply = apply;
    }
}

class Paintings extends Registry {
    look(paint = []) {
        const look = { classes: [], style: {} };
        paint.forEach((entry) => Object.entries(entry).forEach(([id, value]) => this.get(id)?.apply(value, look)));
        return {
            className: look.classes.length ? ` painted ${look.classes.join(" ")}` : "",
            style: look.style,
        };
    }
}

export const painting = new Paintings();

painting.register(
    new Painting("tone", (tone, look) => {
        look.classes.push(`tone-${tone}`);
        delete look.style.backgroundColor;
    }),
);
painting.register(
    new Painting("scale", (level, look) => {
        if (look.classes.some((c) => c.startsWith("tone-"))) return;
        look.classes.push("scaled");
        look.style.backgroundColor = `color-mix(in srgb, var(--paint-high) ${percent(level)}, var(--paint-low))`;
    }),
);
painting.register(
    new Painting("bar", ([start, width], look) => {
        const [from, to] = [percent(start), percent(start + width)];
        look.classes.push("barred");
        look.style.backgroundImage = `linear-gradient(to right, transparent ${from}, var(--paint-bar) ${from}, var(--paint-bar) ${to}, transparent ${to})`;
    }),
);
