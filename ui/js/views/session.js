import { h } from "../core/dom.js";
import { store } from "../core/store.js";
import { live, ROLES } from "../commands/live.js";
import { layout } from "../layout/layout.js";

const SCOPES = [
    ["network", "People on my local network"],
    ["local", "Only this computer"],
];

const field = (label, control) => h("label.field", {}, h("span", {}, label), control);

const choice = (options, value) =>
    h(
        "select",
        {},
        options.map(([id, text]) => h("option", { value: id, selected: id === value }, text)),
    );

class SessionDialog {
    constructor(root, title, text, action) {
        this.root = root;
        this.error = h("p.dialog-error", { role: "alert" });
        this.button = h("button.tool.primary", { type: "submit" }, action);
        this.dialog = h(
            "form.dialog.session",
            {
                role: "dialog",
                "aria-modal": "true",
                "aria-label": title,
                onsubmit: (e) => this.submit(e),
                onkeydown: (e) => e.key === "Escape" && this.close(),
            },
            h("h2.dialog-title", {}, title),
            h("p.dialog-text", {}, text),
            h("div.fields", {}, this.fields()),
            this.error,
            h(
                "div.dialog-actions",
                {},
                h("button.tool", { type: "button", onclick: () => this.close() }, "Cancel"),
                this.button,
            ),
        );
        this.root.append(this.dialog);
        this.root.addEventListener("mousedown", (e) => e.target === this.root && this.close());
    }

    fields() {
        return [];
    }

    prepare() {}

    open() {
        this.error.textContent = "";
        this.prepare();
        this.root.hidden = false;
        this.dialog.querySelector("input")?.focus();
    }

    close() {
        this.root.hidden = true;
    }

    async submit(event) {
        event.preventDefault();
        this.button.disabled = true;
        this.error.textContent = "";
        try {
            await this.send();
            this.close();
            layout.reveal("live");
        } catch (error) {
            this.error.textContent = String(error?.message ?? error);
        } finally {
            this.button.disabled = false;
        }
    }
}

export class HostDialog extends SessionDialog {
    constructor(root) {
        super(
            root,
            "Start hosting",
            "Others join with the code shown once hosting starts. Your files never leave this computer: guests see the data through you, and you can remove them at any time.",
            "Start hosting",
        );
    }

    fields() {
        this.name = h("input", { required: true, maxLength: 40, autocomplete: "off" });
        this.role = choice(ROLES, "viewer");
        this.scope = choice(SCOPES, "network");
        return [field("Your name", this.name), field("Guests can", this.role), field("Who can join", this.scope)];
    }

    prepare() {
        this.name.value = store.live.name ?? "";
    }

    send() {
        return live.host(this.name.value, this.role.value, this.scope.value);
    }
}

export class JoinDialog extends SessionDialog {
    constructor(root) {
        super(root, "Join a session", "Paste the join code the host gave you.", "Join");
    }

    fields() {
        this.code = h("input", { required: true, placeholder: "sera://192.168.1.20:47615/…", autocomplete: "off" });
        this.name = h("input", { required: true, maxLength: 40, autocomplete: "off" });
        return [field("Join code", this.code), field("Your name", this.name)];
    }

    prepare() {
        this.code.value = "";
        this.name.value = store.live.name ?? "";
    }

    send() {
        return live.join(this.code.value, this.name.value);
    }
}
