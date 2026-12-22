import { call } from "../core/ipc.js";
import { h, icon } from "../core/dom.js";

const FIELDS = [
    ["name", "Name", "text", "Sales warehouse"],
    ["host", "Host", "text", "db.example.org"],
    ["port", "Port", "number", ""],
    ["database", "Database", "text", "shop"],
    ["user", "User", "text", "analyst"],
    ["password", "Password", "password", "Kept in the system keychain"],
];

export class ConnectDialog {
    constructor(root) {
        this.root = root;
        this.saved = h("ul.connect-saved", { "aria-label": "Saved connections" });
        this.driver = h("select.connect-input", { "aria-label": "Database" });
        this.inputs = Object.fromEntries(
            FIELDS.map(([key, label, type, placeholder]) => [
                key,
                h("input.connect-input", { type, placeholder, "aria-label": label, spellcheck: "false" }),
            ]),
        );
        this.tls = h("input", { type: "checkbox" });
        this.status = h("p.dialog-text.connect-status", { role: "status" });
        this.open = h("button.tool.primary", { type: "submit" }, "Save and open");
        this.cancel = h("button.tool", { type: "button" }, "Cancel");
        this.driver.onchange = () => this.placeholder();
        this.dialog = h(
            "form.dialog.connect",
            { role: "dialog", "aria-modal": "true", "aria-label": "Connect to a database" },
            h("h2.dialog-title", {}, "Connect to a database"),
            this.saved,
            h(
                "div.connect-grid",
                {},
                h("label.connect-label", {}, "Type", this.driver),
                ...FIELDS.map(([key, label]) => h("label.connect-label", {}, label, this.inputs[key])),
            ),
            h("label.connect-check", {}, this.tls, "Encrypt the connection (TLS)"),
            this.status,
            h("div.dialog-actions", {}, this.cancel, this.open),
        );
        this.root.append(this.dialog);
    }

    placeholder() {
        const driver = this.drivers.find((d) => d.id === this.driver.value);
        this.inputs.port.placeholder = driver ? String(driver.port) : "";
    }

    fill(link = {}) {
        this.editing = link.id ?? "";
        this.driver.value = link.driver ?? this.drivers[0]?.id ?? "";
        FIELDS.forEach(([key]) => (this.inputs[key].value = key === "port" ? link.port || "" : (link[key] ?? "")));
        this.inputs.password.placeholder = link.id ? "Unchanged" : FIELDS.at(-1)[3];
        this.tls.checked = Boolean(link.tls);
        this.placeholder();
    }

    link() {
        const value = (key) => this.inputs[key].value.trim();
        return {
            id: this.editing,
            name: value("name"),
            driver: this.driver.value,
            host: value("host"),
            port: Number(value("port")) || 0,
            database: value("database"),
            user: value("user"),
            tls: this.tls.checked,
        };
    }

    entry({ path, link }, close) {
        const label = this.drivers.find((d) => d.id === link.driver)?.label ?? link.driver;
        return h(
            "li.connect-entry",
            {},
            h(
                "button.connect-open",
                { type: "button", title: `${label} · ${link.host}`, onclick: () => close(path) },
                h("strong", {}, link.name),
                h("span.dim", {}, `${label} · ${link.user ? `${link.user}@` : ""}${link.host}/${link.database}`),
            ),
            h(
                "button.icon-button",
                { type: "button", "aria-label": `Edit ${link.name}`, onclick: () => this.fill(link) },
                icon("code"),
            ),
            h(
                "button.icon-button",
                {
                    type: "button",
                    "aria-label": `Remove ${link.name}`,
                    onclick: async () => {
                        await call("connections.forget", { path });
                        await this.list(close);
                    },
                },
                icon("x"),
            ),
        );
    }

    async list(close) {
        const saved = await call("connections.list");
        this.saved.replaceChildren(...saved.map((entry) => this.entry(entry, close)));
        this.saved.hidden = saved.length === 0;
    }

    async ask() {
        this.drivers ??= await call("connections.drivers");
        this.driver.replaceChildren(...this.drivers.map((d) => h("option", { value: d.id }, d.label)));
        this.fill();
        this.status.textContent = "";
        this.root.hidden = false;
        return new Promise((resolve) => {
            const close = (value) => {
                this.root.hidden = true;
                this.dialog.onsubmit = this.cancel.onclick = this.dialog.onkeydown = null;
                resolve(value);
            };
            this.list(close).then(() => this.inputs.name.focus());
            this.dialog.onsubmit = async (event) => {
                event.preventDefault();
                try {
                    const password = this.inputs.password.value;
                    const saved = await call("connections.save", { link: this.link(), password: password || null });
                    close(saved.path);
                } catch (error) {
                    this.status.textContent = String(error?.message ?? error);
                }
            };
            this.cancel.onclick = () => close(null);
            this.dialog.onkeydown = (event) => event.key === "Escape" && (event.preventDefault(), close(null));
        });
    }
}
