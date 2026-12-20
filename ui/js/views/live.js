import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { live, role, ROLES } from "../commands/live.js";
import { View } from "./view.js";

const ADMITTED = { viewer: "new guests are read-only", editor: "new guests can edit" };

const run = (id, label, primary = false) =>
    h(`button.tool${primary ? ".primary" : ""}`, { type: "button", onclick: () => commands.run(id) }, label);

export class LivePanel extends View {
    constructor(root) {
        super(root, ["live"]);
    }

    person(p) {
        const me = p.id === store.live.me;
        const host = store.live.mode === "host" && !p.host;
        return h(
            "li",
            {},
            h("span.live-dot", { className: `live-dot${p.host ? " host" : ""}` }),
            h("span.live-name", {}, p.name, me && h("small", {}, " (you)")),
            p.host
                ? h("span.live-role", {}, "host")
                : host
                  ? h(
                        "select.live-select",
                        {
                            "aria-label": `Role of ${p.name}`,
                            onchange: (e) => live.assign(p.id, e.target.value),
                        },
                        ROLES.map(([id, text]) => h("option", { value: id, selected: id === p.role }, text)),
                    )
                  : h("span.live-role", {}, role(p.role)),
            host &&
                h(
                    "button.icon-button",
                    { type: "button", title: `Remove ${p.name}`, onclick: () => live.kick(p.id) },
                    icon("x"),
                ),
        );
    }

    people() {
        const all = store.live.participants ?? [];
        return [
            h("div.section-title", {}, `${all.length} in the session`),
            h(
                "ul.live-people",
                {},
                all.map((p) => this.person(p)),
            ),
        ];
    }

    off() {
        return [
            h(
                "p.live-text",
                {},
                "Share this session with people on your network. They see your datasets, processes and chart, and follow what you do; your files stay on this computer.",
            ),
            h("div.live-actions", {}, run("live.host", "Start hosting…", true), run("live.join", "Join…")),
        ];
    }

    host() {
        return [
            h("p.live-text", {}, `Hosting as ${store.live.name} · ${ADMITTED[store.live.role] ?? ""}`),
            h(
                "div.live-code",
                {},
                h("input", { readOnly: true, value: store.live.code, "aria-label": "Join code" }),
                h("button.tool", { type: "button", onclick: () => commands.run("live.copy") }, icon("copy")),
            ),
            ...this.people(),
            h("div.live-actions", {}, run("live.stop", "Stop hosting")),
        ];
    }

    guest() {
        return [
            h("p.live-text", {}, `In ${store.live.host}'s session as ${store.live.name} · ${role(store.live.role)}.`),
            h(
                "label.live-follow",
                {},
                h("input", {
                    type: "checkbox",
                    checked: store.live.follow,
                    onchange: () => commands.run("live.follow"),
                }),
                "Follow the host",
            ),
            ...this.people(),
            h("div.live-actions", {}, run("live.stop", "Leave")),
        ];
    }

    render() {
        this.fill(...(this[store.live.mode]?.() ?? this.off()));
    }
}
