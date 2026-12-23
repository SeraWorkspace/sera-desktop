import { h } from "../core/dom.js";
import { call, dialog } from "../core/ipc.js";
import { Appearance, audit, presets, sections, wardrobe } from "../engine/appearance.js";
import { Studio } from "./studio.js";
import { toasts } from "./toast.js";

const PRESET = "preset:";
const PICTURES = [{ name: "Picture", extensions: ["png", "jpg", "jpeg", "gif", "webp", "avif", "svg"] }];

export class AppearanceStudio extends Studio {
    constructor(root) {
        super(root, { title: "Appearance", kinds: ["app"], className: "appearance", editors: "appearance-editors" });
    }

    blank() {
        return new Appearance();
    }

    body() {
        this.findings = h("ul.appearance-contrast", { "aria-live": "polite", "aria-label": "Contrast check" });
        return [
            h(
                "p.appearance-note",
                {},
                "The app changes while you edit. Apply keeps the look, Cancel puts the previous one back.",
            ),
            this.editors,
            this.findings,
        ];
    }

    groups() {
        return [["Presets", PRESET, presets.all()], ...super.groups()];
    }

    find(key) {
        return key.startsWith(PRESET) ? presets.get(key.slice(PRESET.length)) : super.find(key);
    }

    source(value) {
        return wardrobe.url(value);
    }

    async choose(property) {
        const path = await dialog().open({ multiple: false, directory: false, filters: PICTURES });
        if (!path) return;
        try {
            const { reference } = await call("pictures.import", { path });
            await wardrobe.picture(reference);
            this.set(property, reference);
            this.render();
        } catch (error) {
            toasts.error(error);
        }
    }

    cell(look) {
        const input = this.input(look, this.draft.values[look.id]);
        const field = input.matches("input, select") ? input : input.querySelector("input, select");
        field?.setAttribute("aria-label", look.title);
        input.title = look.title;
        return input;
    }

    matrix(section, owned) {
        const facets = [...new Set(owned.map((look) => look.facet))];
        return h(
            "div.appearance-matrix",
            { style: `--facets: ${facets.length}` },
            h("span"),
            facets.map((facet) => h("span.appearance-facet", {}, facet)),
            section.owners
                .all()
                .flatMap((owner) => [
                    h("span.appearance-owner", {}, owner.title),
                    ...owned.filter((look) => look.owner === owner).map((look) => this.cell(look)),
                ]),
        );
    }

    group(section) {
        const shown = this.draft.properties.filter((look) => look.section === section.id);
        const loose = shown.filter((look) => !look.owner);
        const owned = shown.filter((look) => look.owner);
        return h(
            "section.appearance-group",
            { dataset: { section: section.id } },
            h(
                "header.appearance-head",
                {},
                h("h3.appearance-label", {}, section.title),
                h("button.link", { type: "button", onclick: () => this.reset(section) }, "Reset"),
            ),
            loose.length > 0 &&
                h(
                    "div.appearance-fields",
                    {},
                    loose.map((look) => this.editor(look)),
                ),
            owned.length > 0 && this.matrix(section, owned),
        );
    }

    reset(section) {
        this.draft = this.draft.without(section.id);
        this.render();
        this.change({});
    }

    render() {
        this.editors.replaceChildren(...sections.all().map((section) => this.group(section)));
    }

    async open() {
        const saved = wardrobe.saved;
        await wardrobe.gather(saved);
        this.show(saved.copy({ values: structuredClone(saved.values) }), saved.name);
    }

    async preview() {
        await wardrobe.wear(this.draft);
        const findings = audit.run();
        this.findings.replaceChildren(
            ...(findings.length
                ? findings.map((finding) => h("li.warn", {}, finding))
                : [h("li", {}, "Every surface keeps a readable contrast.")]),
        );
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
