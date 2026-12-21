import { call } from "../core/ipc.js";
import { Registry } from "../core/registry.js";

export class Property {
    constructor(id, title, method, arg) {
        this.id = id;
        this.title = title;
        this.method = method;
        this.arg = arg;
    }

    get input() {
        return "text";
    }

    present(value) {
        return value !== undefined && value !== null && value !== "";
    }

    convert(value) {
        return value;
    }

    call(value) {
        return { name: this.method, args: { [this.arg]: this.convert(value) } };
    }
}

export class ColorProperty extends Property {
    get input() {
        return "color";
    }
}

export class SizeProperty extends Property {
    get input() {
        return "number";
    }

    convert(value) {
        return Math.round(Number(value));
    }
}

export class ChoiceProperty extends Property {
    constructor(id, title, method, arg, choices) {
        super(id, title, method, arg);
        this.choices = choices;
    }

    get input() {
        return "select";
    }
}

export class ToggleProperty extends ChoiceProperty {
    constructor(id, title, method, arg) {
        super(id, title, method, arg, [
            ["", "Default"],
            ["on", "Show"],
            ["off", "Hide"],
        ]);
    }

    convert(value) {
        return value === "on";
    }
}

export class PaletteProperty extends Property {
    get input() {
        return "palette";
    }

    present(value) {
        return Array.isArray(value) && value.length > 0;
    }

    convert(colors) {
        return colors.map((color) => parseInt(color.slice(1), 16));
    }
}

const FONTS = ["", "Inter", "Segoe UI", "Roboto", "Helvetica", "Georgia", "Courier New"];

export const properties = new Registry();

properties.register(new PaletteProperty("palette", "Palette", "palette", "colors"));
properties.register(
    new ChoiceProperty(
        "font",
        "Font",
        "font",
        "name",
        FONTS.map((font) => [font, font || "Default"]),
    ),
);
properties.register(new SizeProperty("fontSize", "Text size", "set_font_size", "px"));
properties.register(new SizeProperty("titleSize", "Title size", "title_size", "px"));
properties.register(new ColorProperty("titleColor", "Title color", "title_color", "color"));
properties.register(new ColorProperty("background", "Background", "set_bg", "color"));
properties.register(new ToggleProperty("gridlines", "Gridlines", "gridlines", "on"));
properties.register(new SizeProperty("animation", "Animation (ms)", "animate", "duration"));

export class Theme {
    constructor({ id = "", name = "", kind = "theme", values = {} } = {}) {
        this.id = id;
        this.name = name;
        this.kind = kind;
        this.values = values;
    }

    get properties() {
        return properties.all();
    }

    calls() {
        return this.properties
            .filter((property) => property.present(this.values[property.id]))
            .map((property) => property.call(this.values[property.id]));
    }

    with(values) {
        return new Theme({ ...this, values: { ...this.values, ...values } });
    }

    toJSON() {
        return { id: this.id, name: this.name, kind: this.kind, values: this.values };
    }
}

class Library {
    async list() {
        return (await call("themes.list")).map((theme) => new Theme(theme));
    }

    async save(theme) {
        const saved = await call("themes.save", { theme });
        return new Theme(saved.theme);
    }

    remove(id) {
        return call("themes.remove", { id });
    }

    async import(path) {
        return new Theme((await call("themes.import", { path })).theme);
    }

    export(theme, path) {
        return call("themes.export", { theme, path });
    }
}

export const library = new Library();
