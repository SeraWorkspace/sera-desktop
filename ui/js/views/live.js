import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { commands } from "../commands/registry.js";
import { live, role, ROLES } from "../commands/live.js";
import { notebooks } from "../commands/notebooks.js";
import { toasts } from "./toast.js";
import { View } from "./view.js";

const ADMITTED = { viewer: "new guests are read-only", editor: "new guests can edit" };

const DRAGGED = "text/x-sera-notebook";

const GROUPS = new Map([
    ["guest", [[true, "Shared notebooks", "The host has not shared a notebook yet."]]],
    [
        "own",
        [
            [true, "Shared with the session", "Drag a notebook here to share it."],
            [false, "Private", "Notebooks you open show up here."],
        ],
    ],
]);

const run = (id, label, primary = false) =>
    h(`button.tool${primary ? ".primary" : ""}`, { type: "button", onclick: () => commands.run(id) }, label);

export class LivePanel extends View {
    constructor(root) {
        super(root, ["live", "sharing"]);
    }

    notebooks() {
        const guest = store.live.mode === "guest";
        const lists = new Map([
            [true, store.sharing.shared ?? []],
            [false, store.sharing.private ?? []],
        ]);
        return [
            h("div.section-title", {}, "Notebooks"),
            ...GROUPS.get(guest ? "guest" : "own").map(([shared, title, empty]) =>
                this.group(shared, title, empty, lists.get(shared), guest),
            ),
        ];
    }

    group(shared, title, empty, list, guest) {
        const zone = h(
            "ul.live-notebooks",
            {
                dataset: { group: shared ? "shared" : "private" },
                ondragover: (event) => {
                    if (guest || !event.dataTransfer.types.includes(DRAGGED)) return;
                    event.preventDefault();
                    zone.classList.add("over");
                },
                ondragleave: () => zone.classList.remove("over"),
                ondrop: (event) => {
                    event.preventDefault();
                    zone.classList.remove("over");
                    const path = event.dataTransfer.getData(DRAGGED);
                    path && notebooks.share(path, shared).catch((error) => toasts.error(error));
                },
            },
            list.length ? list.map((entry) => this.notebook(entry, shared, guest)) : h("li.live-empty", {}, empty),
        );
        return h("div.live-group", {}, h("span.live-group-title", {}, title), zone);
    }

    notebook(entry, shared, guest) {
        const people = (store.live.notebooks?.[entry.path]?.presence ?? []).filter((p) => p.id !== store.live.me);
        return h(
            "li.live-notebook",
            {
                draggable: guest ? null : "true",
                title: entry.path,
                ondragstart: (event) => {
                    event.dataTransfer.setData(DRAGGED, entry.path);
                    event.dataTransfer.effectAllowed = "move";
                },
            },
            icon("code"),
            h(
                "button.live-notebook-name",
                {
                    type: "button",
                    disabled: !entry.exists,
                    onclick: () => notebooks.open(entry.path).catch((error) => toasts.error(error)),
                },
                entry.name,
            ),
            people.length ? h("span.live-notebook-people", {}, people.map((p) => p.name).join(", ")) : null,
            guest
                ? null
                : h(
                      "button.icon-button",
                      {
                          type: "button",
                          title: shared ? `Make ${entry.name} private` : `Share ${entry.name} with the session`,
                          onclick: () => notebooks.share(entry.path, !shared).catch((error) => toasts.error(error)),
                      },
                      icon(shared ? "eye-off" : "link"),
                  ),
        );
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
            ...this.notebooks(),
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
            ...this.notebooks(),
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
            ...this.notebooks(),
            h("div.live-actions", {}, run("live.stop", "Leave")),
        ];
    }

    render() {
        this.fill(...(this[store.live.mode]?.() ?? this.off()));
    }
}
