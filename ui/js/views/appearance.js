import { h } from "../core/dom.js";
import { Appearance, wardrobe } from "../engine/appearance.js";
import { Studio } from "./studio.js";
import { toasts } from "./toast.js";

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
