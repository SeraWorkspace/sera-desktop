import { h } from "../core/dom.js";
import { Registry } from "../core/registry.js";

export class Control {
    constructor(id) {
        this.id = id;
    }

    input(setting, value, change) {
        return h("input", { value: value ?? "", oninput: (e) => change(e.target.value) });
    }

    field(setting, value, change) {
        return h(
            "label.field.setting",
            { title: setting.description || null },
            h("span", {}, setting.title),
            this.input(setting, value, change),
            setting.description && h("small.setting-help", {}, setting.description),
        );
    }
}

class NumberControl extends Control {
    input(setting, value, change) {
        return h("input", {
            type: "number",
            step: "any",
            min: setting.min ?? null,
            max: setting.max ?? null,
            value: value ?? 0,
            oninput: (e) => e.target.value !== "" && change(Number(e.target.value)),
        });
    }
}

class BoolControl extends Control {
    input(setting, value, change) {
        return h("input", { type: "checkbox", checked: Boolean(value), onchange: (e) => change(e.target.checked) });
    }

    field(setting, value, change) {
        const field = super.field(setting, value, change);
        field.classList.add("flag");
        return field;
    }
}

class EnumControl extends Control {
    input(setting, value, change) {
        return h(
            "select",
            { onchange: (e) => change(e.target.value) },
            setting.options.map((option) => h("option", { value: option, selected: option === value }, option)),
        );
    }
}

class ColorControl extends Control {
    input(setting, value, change) {
        const hex = h("input.setting-hex", {
            value: value ?? "#000000",
            spellcheck: false,
            oninput: (e) =>
                /^#[0-9a-f]{6}$/i.test(e.target.value) && ((swatch.value = e.target.value), change(e.target.value)),
        });
        const swatch = h("input", {
            type: "color",
            value: String(value ?? "#000000").slice(0, 7),
            oninput: (e) => ((hex.value = e.target.value), change(e.target.value)),
        });
        return h("span.setting-color", {}, swatch, hex);
    }
}

export const controls = new Registry();
controls.register(new Control("text"));
controls.register(new NumberControl("number"));
controls.register(new BoolControl("bool"));
controls.register(new EnumControl("enum"));
controls.register(new ColorControl("color"));

export function settingField(setting, value, change) {
    return (controls.get(setting.type) ?? controls.get("text")).field(setting, value, change);
}
