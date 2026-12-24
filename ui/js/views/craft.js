import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { crafter } from "../engine/craft.js";
import { param, words } from "../engine/methods.js";
import { input } from "./inputs.js";

const FORMS = new Map([
    ["text", "text"],
    ["color", "color"],
    ["size", "integer"],
    ["angle", "integer"],
    ["side", "text"],
]);

const ORDER = [...FORMS.keys()];

const NAMES = new Map([
    ["text", "Text"],
    ["color", "Color"],
    ["size", "Size"],
    ["angle", "Angle"],
    ["side", "Position"],
]);

const SEEN = new Map([
    ["text", (pick) => pick.text],
    ["color", (pick) => pick.color],
    ["size", (pick) => pick.size || undefined],
]);

const SIDES = [
    ["left", "Align left", "arrow-left"],
    ["center", "Center", "swap"],
    ["right", "Align right", "arrow-right"],
];

const NUDGES = [
    ["arrow-left", "Nudge left", -1, 0],
    ["arrow-up", "Nudge up", 0, -1],
    ["arrow-down", "Nudge down", 0, 1],
    ["arrow-right", "Nudge right", 1, 0],
];

function tool(glyph, title, onclick, disabled = false) {
    return h("button.craft-tool", { type: "button", title, "aria-label": title, disabled, onclick }, icon(glyph));
}

function field(part, edit, pick) {
    const known = part.param(edit) ?? param({ name: edit.args[0], form: FORMS.get(edit.gesture) });
    const shown = crafter.value(edit) ?? SEEN.get(edit.gesture)?.(pick);
    const label = NAMES.get(edit.gesture) ?? words(edit.gesture);
    return h(
        "label.field.craft-field",
        { title: `${edit.method}(${edit.args.join(", ")})`, dataset: { gesture: edit.gesture } },
        h("span", {}, label, h("code", {}, `.${edit.method}`)),
        input(known, shown, {
            label,
            placeholder: known.fallback === null ? "" : String(known.show(known.fallback)),
            onchange: (raw) => known.empty(raw) || crafter.apply(edit.gesture, known.parse(raw)),
        }),
    );
}

function position(part) {
    const gestures = new Set(part.usable.map((edit) => edit.gesture));
    if (!gestures.has("move")) return null;
    return h(
        "div.craft-position",
        { role: "group", "aria-label": "Position" },
        h("span.craft-label", {}, "Position"),
        h(
            "div.craft-row",
            {},
            NUDGES.map(([glyph, title, dx, dy]) => tool(glyph, title, () => crafter.nudge(dx, dy))),
            gestures.has("align") &&
                h(
                    "span.craft-align",
                    {},
                    SIDES.map(([side, title, glyph]) => tool(glyph, title, () => crafter.align(side))),
                ),
        ),
        h(
            "label.craft-snap",
            { title: "Round positions to an 8 pixel grid" },
            h("input", {
                type: "checkbox",
                checked: crafter.snap,
                onchange: (e) => (crafter.snap = e.target.checked),
            }),
            "Snap to grid",
        ),
    );
}

export class CraftPanel {
    constructor(stage, frame) {
        this.stage = stage;
        this.frame = frame;
        this.ring = h("div.craft-ring", { hidden: true, "aria-hidden": "true" });
        this.node = h("aside.craft-panel", { hidden: true, "aria-label": "Chart craft" });
        this.head = h("div.craft-head");
        this.body = h("div.craft-body");
        this.node.append(this.head, this.body);
        stage.append(this.ring, this.node);
        crafter.on("select", () => this.render());
        crafter.on("refresh", () => this.render());
        crafter.on("change", () => this.header());
        crafter.on("box", () => this.place());
        crafter.on("box", () => this.header());
        crafter.on("drag", () => this.place());
        store.on("tool", () => this.render());
        this.node.addEventListener("keydown", (e) => {
            if (e.target.closest("input, select, textarea")) return;
            const key = { key: e.key, shift: e.shiftKey, mod: e.ctrlKey || e.metaKey, alt: e.altKey };
            crafter.key(key) && e.preventDefault();
        });
    }

    place() {
        const pick = crafter.selected;
        this.ring.hidden = !crafter.active || !pick;
        if (this.ring.hidden) return;
        const [x, y, w, h] = pick.box;
        const { dx = 0, dy = 0 } = crafter.drag ?? {};
        this.node.classList.toggle("left", x + w / 2 > this.frame.clientWidth / 2);
        Object.assign(this.ring.style, {
            left: `${this.frame.offsetLeft + x + dx - 3}px`,
            top: `${this.frame.offsetTop + y + dy - 3}px`,
            width: `${w + 6}px`,
            height: `${h + 6}px`,
        });
    }

    header() {
        const part = crafter.part;
        const { undo, redo } = crafter.history;
        this.head.replaceChildren(
            h(
                "strong",
                {},
                part ? part.title : "Craft",
                part?.indexed && crafter.selected.label && h("small", {}, crafter.selected.label),
            ),
            tool("undo", "Undo", () => crafter.undo(), !undo),
            tool("redo", "Redo", () => crafter.redo(), !redo),
            part && tool("reset", "Reset this element", () => crafter.reset(), !crafter.touched()),
            tool("x", "Leave craft mode", () => store.set({ tool: null })),
        );
    }

    render() {
        this.node.hidden = !crafter.active;
        this.place();
        if (!crafter.active) return;
        this.header();
        const part = crafter.part;
        const pick = crafter.selected;
        this.body.replaceChildren(
            ...(part
                ? [
                      ...part.usable
                          .filter((edit) => FORMS.has(edit.gesture))
                          .sort((a, b) => ORDER.indexOf(a.gesture) - ORDER.indexOf(b.gesture))
                          .map((edit) => field(part, edit, pick)),
                      position(part),
                  ].filter(Boolean)
                : [
                      h(
                          "p.craft-hint",
                          {},
                          "Click a title, an axis, the legend, a mark or an annotation to edit it. Every change is a chart method.",
                      ),
                  ]),
        );
    }
}
