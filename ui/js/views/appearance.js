import { h } from "../core/dom.js";
import { Appearance, roles, wardrobe } from "../engine/appearance.js";
import { Studio } from "./studio.js";
import { toasts } from "./toast.js";

function section(title, ...children) {
    return h("section.appearance-group", {}, h("h3.appearance-label", {}, title), ...children);
}

export class AppearanceStudio extends Studio {
    constructor(root) {
        super(root, { title: "Appearance", kinds: ["app"], className: "appearance", editors: "appearance-editors" });
    }

    blank() {
        return new Appearance();
    }

    body() {
        return [
            h(
                "p.appearance-note",
                {},
                "Changes show on the app as you edit. The background stays behind the workspace and the text keeps the light or dark theme's colors.",
            ),
            this.editors,
        ];
    }

    cell(look) {
        const input = this.input(look, this.draft.values[look.id]);
        input.setAttribute("aria-label", look.title);
        input.title = look.title;
        input.placeholder &&= "auto";
        return input;
    }

    type(looks) {
        const facets = [...new Set(looks.map((look) => look.facet))];
        return h(
            "div.appearance-type",
            { style: { "--facets": facets.length } },
            h("span"),
            facets.map((facet) => h("span.appearance-facet", {}, facet)),
            roles
                .all()
                .flatMap((role) => [
                    h("span.appearance-role", {}, role.title),
                    ...looks.filter((look) => look.role === role).map((look) => this.cell(look)),
                ]),
        );
    }

    render() {
        const looks = this.draft.properties;
        this.editors.replaceChildren(
            section(
                "Background",
                h(
                    "div.appearance-fields",
                    {},
                    looks.filter((look) => !look.role).map((look) => this.editor(look)),
                ),
            ),
            section("Type", this.type(looks.filter((look) => look.role))),
        );
    }

    open() {
        const saved = wardrobe.saved;
        this.show(saved.copy({ values: structuredClone(saved.values) }), saved.name);
    }

    preview() {
        wardrobe.wear(this.draft);
    }

    close() {
        wardrobe.restore();
        super.close();
    }

    apply() {
        wardrobe.keep(this.current());
        toasts.show("Saved the app's appearance");
        super.apply();
    }
}
