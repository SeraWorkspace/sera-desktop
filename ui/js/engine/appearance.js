import { Bus } from "../core/bus.js";
import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { preferences } from "../layout/preferences.js";
import { kinds, Property, Theme } from "./themes.js";

const KIND = "app";
const ROOT = ":root:is([data-theme], :not([data-theme]))";
const PICTURE = "picture:";
const SHOWING = 0.5;
const FONTS = [
    "IBM Plex Sans",
    "IBM Plex Mono",
    "Segoe UI",
    "Segoe UI Variable Display",
    "Bahnschrift",
    "Inter",
    "Roboto",
    "Helvetica",
    "Georgia",
    "Palatino Linotype",
    "Cambria",
    "Cascadia Code",
    "Cascadia Mono",
    "JetBrains Mono",
    "Fira Code",
    "Consolas",
    "Courier New",
];
const WEIGHTS = ["", "300", "400", "500", "600", "700"];
const FITS = new Map([
    ["cover", ["cover", "no-repeat"]],
    ["contain", ["contain", "no-repeat"]],
    ["tile", ["auto", "repeat"]],
    ["center", ["auto", "no-repeat"]],
]);
const PLACES = [
    ["center", "Center"],
    ["top", "Top"],
    ["bottom", "Bottom"],
    ["left", "Left"],
    ["right", "Right"],
];
const SPACES = [2, 4, 6, 8, 12, 16, 24, 32, 48];
const HEIGHTS = new Map([
    ["--control-h", 26],
    ["--control-h-sm", 22],
    ["--control-h-lg", 30],
    ["--panel-header-h", 30],
    ["--toolbar-h", 40],
    ["--status-h", 24],
]);
const TEXTS = new Map([
    ["--text-2xs", 10],
    ["--text-xs", 11],
    ["--text-sm", 12],
    ["--text-md", 13],
    ["--text-lg", 15],
    ["--text-xl", 18],
    ["--text-2xl", 24],
]);
const DENSITIES = new Map([
    ["compact", 0.8],
    ["comfortable", 1.22],
]);
const INKS = {
    dark: ["#e4e6ea", "#9da4af", "#737a85"],
    light: ["#16181c", "#4c525c", "#767c86"],
};
const mix = (color, share, other = "transparent") => `color-mix(in srgb, ${color} ${share}%, ${other})`;
const MAP = "map";
const LAND = ["#1a1a2e", "#151b23"];
const COAST = "#2a2a4a";
const SEA = new Map([
    ["#111633", "#33406e"],
    ["#0d1424", "#2a3a6e"],
]);

export class Rgb {
    static hex(text) {
        const digits = String(text ?? "").replace("#", "");
        const full = digits.length < 6 ? [...digits.slice(0, 3)].map((d) => d + d).join("") : digits.slice(0, 6);
        return new Rgb([0, 2, 4].map((at) => parseInt(full.slice(at, at + 2), 16) || 0));
    }

    constructor(channels, alpha = 1) {
        this.channels = channels;
        this.alpha = alpha;
    }

    get luminance() {
        const [r, g, b] = this.channels.map((value) => {
            const unit = value / 255;
            return unit <= 0.03928 ? unit / 12.92 : ((unit + 0.055) / 1.055) ** 2.4;
        });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    }

    get dark() {
        return this.luminance < 0.18;
    }

    over(ground) {
        const a = this.alpha;
        return new Rgb(this.channels.map((value, at) => value * a + ground.channels[at] * (1 - a)));
    }

    get code() {
        return `#${this.channels.map((value) => Math.round(value).toString(16).padStart(2, "0")).join("")}`;
    }

    contrast(other) {
        const [light, dark] = [this.luminance, other.luminance].sort((x, y) => y - x);
        return (light + 0.05) / (dark + 0.05);
    }
}

export class Section {
    constructor(id, title, { owners = null } = {}) {
        this.id = id;
        this.title = title;
        this.owners = owners;
    }
}

export class Owner {
    constructor(id, title, selector) {
        this.id = id;
        this.title = title;
        this.selector = selector;
    }
}

export class TextRole extends Owner {
    constructor(id, title, selector, { family = [selector, "font-family"], fallback = "var(--font)" } = {}) {
        super(id, title, selector);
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

export const surfaces = new Registry();

surfaces.register(new Owner("toolbar", "Toolbar", ".toolbar"));
surfaces.register(new Owner("sidebar", "Sidebar", ".dock.left"));
surfaces.register(new Owner("workspace", "Workspace", ".main"));
surfaces.register(new Owner("inspector", "Inspector", ".dock.right"));
surfaces.register(new Owner("status", "Status bar", ".status"));

export const sections = new Registry();

sections.register(new Section("color", "Mode and accent"));
sections.register(new Section("surfaces", "Surfaces", { owners: surfaces }));
sections.register(new Section("shape", "Shape and density"));
sections.register(new Section("backdrop", "Background picture"));
sections.register(new Section("type", "Type", { owners: roles }));

export class Look extends Property {
    constructor(id, title, selector, property, { section, owner = null, facet = "", initial } = {}) {
        super(id, title, selector, property);
        this.section = section;
        this.owner = owner;
        this.facet = facet;
        this.initial = initial;
    }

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
    constructor(id, title, selector, property, choices, options) {
        super(id, title, selector, property, options);
        this.choices = choices;
    }

    get input() {
        return "select";
    }
}

export class SettingLook extends ChoiceLook {
    declarations() {
        return [];
    }
}

export class ModeLook extends SettingLook {
    constructor() {
        super(
            "mode",
            "Mode",
            ":root",
            "data-theme",
            [
                ["", "Follow the toolbar"],
                ["light", "Light"],
                ["dark", "Dark"],
            ],
            { section: "color" },
        );
    }
}

export class ChartsLook extends SettingLook {
    constructor() {
        super(
            "charts",
            "Charts",
            ".chart-stage",
            "",
            [
                ["", "Follow the app on screen"],
                ["exports", "Follow the app on screen and in exports"],
                ["engine", "Keep SeraPlot's own colors"],
            ],
            { section: "color" },
        );
    }

    follows(value, exporting) {
        return exporting ? value === "exports" : value !== "engine";
    }
}

export class ColorLook extends Look {
    get input() {
        return "color";
    }

    tokens(value) {
        return [[this.property, value]];
    }

    declarations(value) {
        return this.tokens(value).map(([property, color]) => [this.selector, property, color]);
    }
}

export class AccentLook extends ColorLook {
    constructor() {
        super("accent", "Accent", ROOT, "--accent", { section: "color" });
    }

    tokens(value) {
        const ink = Rgb.hex(value).luminance > 0.36 ? "#14120d" : "#ffffff";
        return [
            ["--accent", value],
            ["--accent-hover", mix(value, 84, "var(--fg)")],
            ["--accent-soft", mix(value, 14)],
            ["--accent-line", mix(value, 50)],
            ["--focus", value],
            ["--focus-ring", mix(value, 55)],
            ["--selection", mix(value, 22)],
            ["--solid", value],
            ["--on-accent", ink],
            ["--on-solid", ink],
            ["--chart-focus", value],
            ["--code-decorator", value],
        ];
    }
}

export class TintLook extends ColorLook {
    constructor(surface) {
        super(`${surface.id}Tint`, `${surface.title} color`, surface.selector, "--tint", {
            section: "surfaces",
            owner: surface,
            facet: "Color",
        });
    }

    tokens(value) {
        const [fg, fg2, fg3] = Rgb.hex(value).dark ? INKS.dark : INKS.light;
        return [
            ["--tint", value],
            ["--bg", value],
            ["--surface", mix(value, 97, "var(--fg)")],
            ["--raised", mix(value, 93, "var(--fg)")],
            ["--hover", mix(value, 91, "var(--fg)")],
            ["--active", mix(value, 85, "var(--fg)")],
            ["--line", mix(value, 89, "var(--fg)")],
            ["--line-strong", mix(value, 80, "var(--fg)")],
            ["--code-bg", mix(value, 92, "#000")],
            ["--fg", fg],
            ["--fg-2", fg2],
            ["--fg-3", fg3],
        ];
    }
}

export class RangeLook extends Look {
    constructor(id, title, selector, property, [min, max, step], scale, unit, options) {
        super(id, title, selector, property, options);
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

export class VeilLook extends RangeLook {
    constructor(surface) {
        super(
            `${surface.id}Veil`,
            `${surface.title} opacity`,
            surface.selector,
            "--veil",
            [0, 100, 1],
            (v) => `${v}%`,
            "%",
            { section: "surfaces", owner: surface, facet: "Opacity on a picture", initial: 80 },
        );
    }
}

export class ScaleLook extends RangeLook {
    constructor(id, title, table, [min, max, step], { floor = 0, ...options } = {}) {
        super(id, title, ROOT, "", [min, max, step], (v) => v / 100, "%", options);
        this.table = table;
        this.floor = floor;
    }

    declarations(value) {
        const factor = this.convert(value);
        return [...this.table].map(([property, base]) => [
            this.selector,
            property,
            `${Math.max(this.floor, Math.round(base * factor))}px`,
        ]);
    }
}

export class DensityLook extends ChoiceLook {
    constructor() {
        super(
            "density",
            "Density",
            ROOT,
            "",
            [
                ["", "Regular"],
                ["compact", "Compact"],
                ["comfortable", "Comfortable"],
            ],
            { section: "shape" },
        );
    }

    declarations(value) {
        const factor = DENSITIES.get(value) ?? 1;
        const size = (base) => `${Math.max(1, Math.round(base * factor))}px`;
        return [
            ...SPACES.map((base, at) => [`--space-${at + 1}`, size(base)]),
            ...[...HEIGHTS].map(([property, base]) => [property, size(base)]),
        ].map(([property, value]) => [this.selector, property, value]);
    }
}

export class RadiusLook extends RangeLook {
    constructor() {
        super("radius", "Corner radius", ROOT, "--radius", [0, 12, 1], (v) => v, "px", {
            section: "shape",
            initial: 4,
        });
    }

    declarations(value) {
        const radius = this.convert(value);
        return [
            ["--radius-sm", Math.round(radius * 0.75)],
            ["--radius", radius],
            ["--radius-lg", Math.round(radius * 1.5)],
        ].map(([property, size]) => [this.selector, property, `${size}px`]);
    }
}

export class PictureLook extends Look {
    get input() {
        return "image";
    }

    get accept() {
        return "image/png,image/jpeg,image/gif,image/webp,image/avif,image/svg+xml";
    }

    declarations(value, pictures = new Map()) {
        const url = pictures.get(value) ?? (String(value).startsWith(PICTURE) ? "" : value);
        return url ? [[this.selector, this.property, `url("${url}")`]] : [];
    }
}

export class FitLook extends ChoiceLook {
    constructor() {
        super(
            "backdropFit",
            "Fit",
            ":root",
            "--backdrop-size",
            [
                ["cover", "Fill"],
                ["contain", "Fit"],
                ["tile", "Tile"],
                ["center", "Center"],
            ],
            { section: "backdrop" },
        );
    }

    declarations(value) {
        const [size, repeat] = FITS.get(value) ?? FITS.get("cover");
        return [
            [this.selector, this.property, size],
            [this.selector, "--backdrop-repeat", repeat],
        ];
    }
}

export class TypefaceLook extends Look {
    constructor(role) {
        super(`${role.id}Font`, `${role.title} font`, ...role.family, {
            section: "type",
            owner: role,
            facet: "Font",
        });
        this.fallback = role.fallback;
        this.suggestions = FONTS;
    }

    get input() {
        return "text";
    }

    convert(value) {
        return `"${String(value).replace(/["\\;{}]/g, "")}", ${this.fallback}`;
    }
}

export class SizeLook extends Look {
    constructor(role) {
        super(`${role.id}Size`, `${role.title} size (px)`, role.selector, "font-size", {
            section: "type",
            owner: role,
            facet: "Size",
        });
    }

    get input() {
        return "number";
    }

    convert(value) {
        return `${Math.max(8, Math.min(32, Math.round(Number(value))))}px`;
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
            { section: "type", owner: role, facet: "Weight" },
        );
    }
}

export const looks = new Registry();

looks.register(new ModeLook());
looks.register(new AccentLook());
looks.register(new ChartsLook());
surfaces.all().forEach((surface) => {
    looks.register(new TintLook(surface));
    looks.register(new VeilLook(surface));
});
looks.register(new DensityLook());
looks.register(new RadiusLook());
looks.register(new PictureLook("backdrop", "Image or GIF", ":root", "--backdrop-image", { section: "backdrop" }));
looks.register(new FitLook());
looks.register(
    new ChoiceLook("backdropPlace", "Position", ":root", "--backdrop-position", PLACES, { section: "backdrop" }),
);
[
    ["backdropOpacity", "Strength", "--backdrop-opacity", [5, 100, 1], (v) => v / 100, "%", 100],
    ["backdropBlur", "Blur", "--backdrop-blur", [0, 24, 1], (v) => `${v}px`, "px", 0],
    ["backdropDim", "Brightness", "--backdrop-brightness", [20, 140, 1], (v) => v / 100, "%", 100],
    ["backdropSaturate", "Saturation", "--backdrop-saturate", [0, 200, 1], (v) => v / 100, "%", 100],
    ["backdropVeil", "Panels opacity", "--veil", [0, 100, 1], (v) => `${v}%`, "%", 80],
].forEach(([id, title, property, range, scale, unit, initial]) =>
    looks.register(new RangeLook(id, title, ":root", property, range, scale, unit, { section: "backdrop", initial })),
);
looks.register(
    new ScaleLook("textScale", "Text scale", TEXTS, [80, 140, 1], { section: "type", floor: 8, initial: 100 }),
);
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

    present(look) {
        return look.present(this.values[look.id]);
    }

    shown() {
        return this.properties.filter((look) => this.present(look));
    }

    get pictures() {
        return this.shown()
            .filter((look) => look instanceof PictureLook)
            .map((look) => String(this.values[look.id]));
    }

    without(section) {
        const values = Object.entries(this.values).filter(([id]) => looks.get(id)?.section !== section);
        return this.copy({ values: Object.fromEntries(values) });
    }

    css(pictures) {
        const rules = new Map();
        this.shown()
            .flatMap((look) => look.declarations(this.values[look.id], pictures))
            .forEach(([selector, property, value]) =>
                rules.set(selector, [...(rules.get(selector) ?? []), `${property}: ${value};`]),
            );
        return [...rules].map(([selector, lines]) => `${selector} { ${lines.join(" ")} }`).join("\n");
    }
}

kinds.set(KIND, Appearance);

export const presets = new Registry();

[
    [
        "graphite",
        "Graphite",
        {
            mode: "dark",
            accent: "#8fb3d9",
            toolbarTint: "#16181c",
            sidebarTint: "#16181c",
            workspaceTint: "#0f1114",
            inspectorTint: "#16181c",
            statusTint: "#0c0d10",
            radius: 3,
        },
    ],
    [
        "paper",
        "Paper",
        {
            mode: "light",
            accent: "#a4442a",
            toolbarTint: "#efebe1",
            sidebarTint: "#f3efe6",
            workspaceTint: "#faf8f3",
            inspectorTint: "#f3efe6",
            statusTint: "#e9e4d8",
            headingsFont: "Georgia",
            headingsWeight: "600",
            radius: 2,
        },
    ],
    [
        "harbor",
        "Harbor",
        {
            mode: "dark",
            accent: "#5cc0b1",
            toolbarTint: "#0f1922",
            sidebarTint: "#111c26",
            workspaceTint: "#0b131b",
            inspectorTint: "#111c26",
            statusTint: "#0a1017",
            radius: 5,
        },
    ],
    [
        "terminal",
        "Terminal",
        {
            mode: "dark",
            accent: "#9bd46c",
            toolbarTint: "#0b0d0b",
            sidebarTint: "#0d100d",
            workspaceTint: "#080a08",
            inspectorTint: "#0d100d",
            statusTint: "#060706",
            interfaceFont: "Cascadia Mono",
            headingsFont: "Cascadia Mono",
            codeFont: "Cascadia Mono",
            density: "compact",
            radius: 0,
        },
    ],
    [
        "atelier",
        "Atelier",
        {
            mode: "light",
            accent: "#2c5d8f",
            toolbarTint: "#f2f3f5",
            sidebarTint: "#f2f3f5",
            workspaceTint: "#fbfbfc",
            inspectorTint: "#f2f3f5",
            statusTint: "#e8eaee",
            headingsFont: "Segoe UI Variable Display",
            density: "comfortable",
            textScale: 106,
            radius: 6,
        },
    ],
].forEach(([id, name, values]) => presets.register(new Appearance({ id, name, values })));

export class Audit {
    static PAIRS = [
        ["text", "--fg", 4.5],
        ["secondary text", "--fg-2", 4.5],
        ["muted text", "--fg-3", 3],
        ["accent", "--accent", 3],
    ];

    #context = new OffscreenCanvas(1, 1).getContext("2d", { willReadFrequently: true });

    rgb(color) {
        const context = this.#context;
        context.clearRect(0, 0, 1, 1);
        context.fillStyle = "transparent";
        context.fillStyle = color;
        context.fillRect(0, 0, 1, 1);
        const [r, g, b, a] = context.getImageData(0, 0, 1, 1).data;
        return new Rgb([r, g, b], a / 255);
    }

    token(element, name) {
        const probe = element.appendChild(document.createElement("i"));
        probe.style.cssText = `position:absolute;visibility:hidden;color:var(${name})`;
        const color = getComputedStyle(probe).color;
        probe.remove();
        return this.rgb(color);
    }

    ground(element) {
        const chain = [];
        for (let at = element; at; at = at.parentElement) chain.push(this.rgb(getComputedStyle(at).backgroundColor));
        return chain.reduceRight((under, paint) => paint.over(under), new Rgb([0, 0, 0]));
    }

    check(surface, element) {
        const paint = this.rgb(getComputedStyle(element).backgroundColor);
        const ground = this.ground(element);
        const contrasts = Audit.PAIRS.map(([what, name, minimum]) => [
            what,
            minimum,
            this.token(element, name).over(ground).contrast(ground),
        ])
            .filter(([, minimum, ratio]) => ratio < minimum)
            .map(([what, minimum, ratio]) => `${surface.title}: ${what} at ${ratio.toFixed(1)}:1, needs ${minimum}:1`);
        const shows = document.documentElement.hasAttribute("data-backdrop") && paint.alpha < SHOWING;
        return shows
            ? [...contrasts, `${surface.title}: the picture shows through at ${Math.round((1 - paint.alpha) * 100)}%`]
            : contrasts;
    }

    run() {
        const root = document.documentElement;
        const page = this.ground(root);
        const findings = surfaces
            .all()
            .map((surface) => [surface, document.querySelector(surface.selector)])
            .filter(([, element]) => element?.getClientRects().length)
            .flatMap(([surface, element]) => this.check(surface, element));
        const solid = this.token(root, "--solid").over(page);
        const ink = this.token(root, "--on-solid").over(solid).contrast(solid);
        return ink < 4.5 ? [...findings, `Buttons: text on the accent at ${ink.toFixed(1)}:1, needs 4.5:1`] : findings;
    }
}

class Wardrobe extends Bus {
    #style = null;
    #pictures = new Map();
    #ticket = 0;
    #worn = new Appearance();

    get worn() {
        return this.#worn;
    }

    ambience(style = {}, exporting = false, kind = "") {
        const stage = document.querySelector(".chart-stage") ?? document.querySelector(".main");
        const charts = looks.get("charts");
        if (!stage || style.background || !charts.follows(this.#worn.values.charts, exporting)) return [];
        const ground = audit.ground(stage);
        const ink = audit.token(stage, "--fg").over(ground);
        return [
            { name: "set_bg", args: { color: ground.code } },
            { name: "title_color", args: { color: ink.code } },
            ...(kind === MAP ? [{ name: "inject_css", args: { css: land(stage, ground) } }] : []),
        ];
    }

    get saved() {
        return new Appearance(preferences.get("appearance", {}));
    }

    url(reference) {
        return this.#pictures.get(reference) ?? reference;
    }

    async picture(reference) {
        if (!reference.startsWith(PICTURE) || this.#pictures.has(reference)) return;
        const { url } = await call("pictures.read", { reference });
        const blob = await (await fetch(url)).blob();
        this.#pictures.set(reference, URL.createObjectURL(blob));
    }

    gather(appearance) {
        return Promise.all(appearance.pictures.map((reference) => this.picture(reference).catch(() => {})));
    }

    async wear(appearance) {
        const ticket = ++this.#ticket;
        await this.gather(appearance);
        ticket === this.#ticket && this.dress(appearance);
    }

    dress(appearance) {
        this.#style ??= document.head.appendChild(
            Object.assign(document.createElement("style"), { id: "appearance-style" }),
        );
        this.#style.textContent = appearance.css(this.#pictures);
        const root = document.documentElement;
        const ready = (reference) => !reference.startsWith(PICTURE) || this.#pictures.has(reference);
        root.toggleAttribute("data-backdrop", appearance.pictures.some(ready));
        const mode = appearance.values.mode || preferences.get("theme", null);
        mode ? (root.dataset.theme = mode) : root.removeAttribute("data-theme");
        this.#worn = appearance;
        this.emit("worn", appearance);
    }

    async settle(appearance) {
        const loose = appearance
            .shown()
            .filter((look) => look instanceof PictureLook && String(appearance.values[look.id]).startsWith("data:"));
        if (!loose.length) return appearance;
        const kept = await Promise.all(
            loose.map(async (look) => [
                look.id,
                (await call("pictures.keep", { url: appearance.values[look.id] })).reference,
            ]),
        );
        return appearance.with(Object.fromEntries(kept));
    }

    async restore() {
        const saved = this.saved;
        const settled = await this.settle(saved).catch(() => saved);
        settled === saved || preferences.set("appearance", settled.toJSON());
        await this.wear(settled);
    }

    keep(appearance) {
        preferences.set("appearance", appearance.toJSON());
        return this.wear(appearance);
    }

    mode(theme) {
        const saved = this.saved;
        return saved.values.mode ? this.keep(saved.with({ mode: theme })) : this.wear(saved);
    }
}

export const wardrobe = new Wardrobe();
export const audit = new Audit();

function land(stage, ground) {
    const fill = audit.token(stage, "--active").over(ground).code;
    const coast = audit.token(stage, "--line-strong").over(ground).code;
    const sea = audit.token(stage, "--surface").over(ground).code;
    return [
        `${LAND.map((color) => `path[fill="${color}"]`).join(",")}{fill:${fill}}`,
        `path[stroke="${COAST}"]{stroke:${coast}}`,
        ...[...SEA].map(([water, rim]) => `circle[fill="${water}"][stroke="${rim}"]{fill:${sea};stroke:${coast}}`),
    ].join("");
}
