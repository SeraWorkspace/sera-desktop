import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { actions } from "../commands/actions.js";
import { toasts } from "../views/toast.js";
import { bound, bridge, describe } from "./bridge.js";
import { changed, drift } from "./live.js";

const act = (title, glyph, run) =>
    h(
        "button.link-action",
        {
            type: "button",
            title,
            onclick: (event) => {
                event.stopPropagation();
                Promise.resolve(run()).catch((error) => toasts.error(error));
            },
        },
        icon(glyph),
        h("span", {}, title),
    );

export function banner(cell, index) {
    const bind = bound(cell);
    if (!bind) return null;
    const open = store.datasets.find((d) => d.path === bind.source && (d.section ?? null) === (bind.section ?? null));
    const found = drift(bind);
    return h(
        found ? "div.cell-link.drifted" : "div.cell-link",
        { title: "In Sera Desktop the data comes straight from the app; Jupyter runs the code below instead" },
        h("span.cell-link-glyph", {}, icon("link")),
        h("code.cell-link-name", {}, bind.variable),
        h("span.cell-link-arrow", { "aria-hidden": "true" }, "←"),
        h("span.cell-link-source", {}, describe(bind)),
        found && h("span.cell-link-drift", {}, changed(found)),
        h(
            "span.cell-link-actions",
            {},
            act("Refresh", "reset", () => bridge.run(index)),
            act("Change…", "filter", () =>
                actions.sender.open(open?.id ?? store.active, {
                    name: bind.variable,
                    library: bind.library,
                    raw: bind.raw,
                }),
            ),
            act("Unlink", "x", () => bridge.unlink(index)),
        ),
    );
}
