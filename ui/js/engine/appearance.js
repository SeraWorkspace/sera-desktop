import { Registry } from "../core/registry.js";
import { preferences } from "../layout/preferences.js";
import { kinds, Property, Theme } from "./themes.js";

const KIND = "app";
const FONTS = ["", "Inter", "Segoe UI", "Roboto", "Helvetica", "Georgia", "Cascadia Mono", "Consolas", "Courier New"];
const WEIGHTS = ["", "300", "400", "500", "600", "700"];
const FITS = new Map([
    ["cover", ["cover", "no-repeat"]],
    ["contain", ["contain", "no-repeat"]],
    ["tile", ["auto", "repeat"]],
    ["center", ["auto", "no-repeat"]],
]);

export class TextRole {
    constructor(id, title, selector, { family = [selector, "font-family"], fallback = "var(--font)" } = {}) {
        this.id = id;
        this.title = title;
        this.selector = selector;
        this.family = family;
        this.fallback = fallback;
    }
}

export const roles = new Registry();

roles.register(
    new TextRole("interface", "Interface", "body", { family: [":root", "--font"], fallback: "system-ui, sans-serif" }),
);
roles.register(new TextRole("headings", "Headings", ".panel-header, .dialog-title, h1, h2, h3"));
roles.register(new TextRole("table", "Table", ".cell"));
roles.register(
    new TextRole("code", "Code", "code, kbd, pre, .script-line", {
        family: [":root", "--mono"],
        fallback: "monospace",
    }),
);

export class Look extends Property {
    get selector() {
        return this.method;
    }

    get property() {
        return this.arg;
    }

    declarations(value) {
        return [[this.selector, this.property, this.convert(value)]];
    }
}

export class ChoiceLook extends Look {
    constructor(id, title, selector, property, choices) {
        super(id, title, selector, property);
        this.choices = choices;
    }

    get input() {
        return "select";
    }
}

export class TypefaceLook extends ChoiceLook {
    constructor(role) {
        super(
            `${role.id}Font`,
            `${role.title} font`,
            ...role.family,
            FONTS.map((font) => [font, font || "Default"]),
        );
        this.fallback = role.fallback;
        this.role = role;
        this.facet = "Font";
    }

    convert(value) {
        return `"${value}", ${this.fallback}`;
    }
}

export class WeightLook extends ChoiceLook {
    constructor(role) {
        super(
            `${role.id}Weight`,
            `${role.title} weight`,
            role.selector,
            "font-weight",
            WEIGHTS.map((weight) => [weight, weight || "Default"]),
        );
        this.role = role;
        this.facet = "Weight";
    }
}

export class SizeLook extends Look {
    constructor(role) {
        super(`${role.id}Size`, `${role.title} size (px)`, role.selector, "font-size");
        this.role = role;
        this.facet = "Size";
    }

    get input() {
        return "number";
    }

    convert(value) {
        return `${Math.max(8, Math.min(32, Math.round(Number(value))))}px`;
    }
}

export class PictureLook extends Look {
    get input() {
        return "image";
    }

    get accept() {
        return "image/png,image/jpeg,image/gif,image/webp,image/svg+xml";
    }

    convert(value) {
        return `url("${value}")`;
    }
}

export class FitLook extends ChoiceLook {
    constructor(id, title) {
        super(id, title, ":root", "--backdrop-size", [
            ["cover", "Fill"],
            ["contain", "Fit"],
            ["tile", "Tile"],
            ["center", "Center"],
        ]);
    }

    declarations(value) {
        const [size, repeat] = FITS.get(value) ?? FITS.get("cover");
        return [
            [this.selector, this.property, size],
            [this.selector, "--backdrop-repeat", repeat],
        ];
    }
}

export class RangeLook extends Look {
    constructor(id, title, selector, property, [min, max, step], scale, unit) {
        super(id, title, selector, property);
        this.range = { min, max, step };
        this.scale = scale;
        this.unit = unit;
    }

    get input() {
        return "range";
    }

    convert(value) {
        const clamped = Math.max(this.range.min, Math.min(this.range.max, Number(value)));
        return this.scale(clamped);
    }
}

export const looks = new Registry();

looks.register(new PictureLook("backdrop", "Image or GIF", ":root", "--backdrop-image"));
looks.register(new FitLook("backdropFit", "Fit"));
looks.register(
    new RangeLook("backdropOpacity", "Opacity", ":root", "--backdrop-opacity", [5, 60, 1], (v) => v / 100, "%"),
);
looks.register(new RangeLook("backdropBlur", "Blur", ":root", "--backdrop-blur", [0, 20, 1], (v) => `${v}px`, "px"));
roles.all().forEach((role) => {
    looks.register(new TypefaceLook(role));
    looks.register(new SizeLook(role));
    looks.register(new WeightLook(role));
});

export class Appearance extends Theme {
    constructor(theme = {}) {
        super({ ...theme, kind: KIND });
    }

    get properties() {
        return looks.all();
    }

    get backdrop() {
        return this.present(looks.get("backdrop"));
    }

    present(look) {
        return look.present(this.values[look.id]);
    }

    css() {
        const rules = new Map();
        this.properties
            .filter((look) => this.present(look))
            .flatMap((look) => look.declarations(this.values[look.id]))
            .forEach(([selector, property, value]) =>
                rules.set(selector, [...(rules.get(selector) ?? []), `${property}: ${value};`]),
            );
        return [...rules].map(([selector, lines]) => `${selector} { ${lines.join(" ")} }`).join("\n");
    }
}

kinds.set(KIND, Appearance);

class Wardrobe {
    #style = null;

    get saved() {
        return new Appearance(preferences.get("appearance", {}));
    }

    wear(appearance) {
        this.#style ??= document.head.appendChild(Object.assign(document.createElement("style"), { id: "appearance" }));
        this.#style.textContent = appearance.css();
        document.documentElement.toggleAttribute("data-backdrop", appearance.backdrop);
    }

    restore() {
        this.wear(this.saved);
    }

    keep(appearance) {
        preferences.set("appearance", appearance.toJSON());
        this.wear(appearance);
    }
}

export const wardrobe = new Wardrobe();
