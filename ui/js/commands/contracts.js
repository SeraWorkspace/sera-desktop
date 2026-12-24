import { Bus } from "../core/bus.js";
import { call, dialog } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { finder } from "./find.js";

const DELAY = 250;
const FILTERS = [{ name: "Data contract", extensions: ["json"] }];

export class Field {
    constructor(name, label, kind = "number", hint = "") {
        this.name = name;
        this.label = label;
        this.kind = kind;
        this.hint = hint;
    }

    read(text) {
        if (this.kind === "number") return text.trim() === "" ? undefined : Number(text);
        if (this.kind === "list")
            return text
                .split(",")
                .map((value) => value.trim())
                .filter(Boolean);
        return text.trim() || undefined;
    }

    show(value) {
        if (value === undefined || value === null) return "";
        return Array.isArray(value) ? value.join(", ") : String(value);
    }
}

export class RuleForm {
    constructor(id, fields, describe) {
        this.id = id;
        this.fields = fields;
        this.describe = describe;
    }
}

const bounds = (p) =>
    [p.min !== undefined && `≥ ${p.min}`, p.max !== undefined && `≤ ${p.max}`].filter(Boolean).join(" and ") ||
    "any value";

export const forms = new Registry();
forms.register(new RuleForm("kind", [new Field("kind", "Type", "kind")], (p) => p.kind ?? "any type"));
forms.register(new RuleForm("range", [new Field("min", "Min"), new Field("max", "Max")], bounds));
forms.register(
    new RuleForm("nulls", [new Field("share", "Missing share allowed", "number", "0 to 1")], (p) =>
        p.share ? `at most ${Math.round(p.share * 100)} % missing` : "no missing cell",
    ),
);
forms.register(new RuleForm("unique", [], () => "no repeated value"));
forms.register(
    new RuleForm("allowed", [new Field("values", "Values", "list", "comma separated")], (p) =>
        (p.values ?? []).join(", "),
    ),
);
forms.register(
    new RuleForm("fresh", [new Field("days", "Days")], (p) => `newest date at most ${p.days ?? "?"} days old`),
);
forms.register(new RuleForm("rows", [new Field("min", "Min"), new Field("max", "Max")], (p) => `${bounds(p)} rows`));
forms.register(
    new RuleForm(
        "expression",
        [new Field("expression", "Expression", "text", "row.revenue >= row.cost")],
        (p) => p.expression ?? "",
    ),
);

class Contracts extends Bus {
    rules = [];
    contract = { clauses: [] };
    exists = false;
    file = "";
    report = null;
    history = [];
    status = new Map();
    unfolded = false;
    #ticket = 0;
    #timer = 0;
    #last = "";

    async start() {
        this.rules = await call("contracts.rules");
        store.on("active", () => this.later("open"));
        store.on("revision", () => this.later("refresh"));
        store.on("datasets", () => this.prune());
    }

    later(reason) {
        clearTimeout(this.#timer);
        this.#timer = setTimeout(() => this.load(reason).catch((error) => this.open() && toasts.error(error)), DELAY);
    }

    open() {
        return store.datasets.some((d) => d.id === store.active);
    }

    prune() {
        const open = new Set(store.datasets.map((d) => d.id));
        [...this.status.keys()].filter((id) => !open.has(id)).forEach((id) => this.status.delete(id));
    }

    rule(id) {
        return this.rules.find((r) => r.id === id);
    }

    describe(clause) {
        return forms.get(clause.rule)?.describe(clause.params ?? {}) ?? "";
    }

    async load(reason = "open") {
        const id = store.active;
        if (id === null) return;
        const key = `${id}:${store.revision}`;
        const same = key === this.#last;
        this.#last = key;
        const ticket = ++this.#ticket;
        const found = await call("contracts.get", { id });
        if (ticket !== this.#ticket) return;
        Object.assign(this, { contract: found.contract, exists: found.exists, file: found.file });
        same && reason !== "check" ? this.emit("change") : await this.check(reason, ticket);
    }

    async check(reason = "check", ticket = ++this.#ticket) {
        const id = store.active;
        if (id === null) return;
        const report = await call("contracts.check", { id, reason });
        const history = report.exists ? await call("contracts.history", { id }) : [];
        if (ticket !== this.#ticket) return;
        this.report = report;
        this.history = history;
        report.exists ? this.status.set(id, report.passed) : this.status.delete(id);
        this.emit("change");
    }

    async save(contract) {
        await call("contracts.set", { id: store.active, contract });
        await this.load("check");
    }

    async suggest() {
        return call("contracts.suggest", { id: store.active });
    }

    async export() {
        const path = await dialog().save({ defaultPath: "contract.json", filters: FILTERS });
        if (!path) return;
        await call("contracts.export", { id: store.active, path });
        toasts.show("Exported the contract");
    }

    async import() {
        const path = await dialog().open({ multiple: false, directory: false, filters: FILTERS });
        if (!path) return;
        await call("contracts.import", { id: store.active, path });
        await this.load("check");
        toasts.show("Imported the contract");
    }

    rows(outcome) {
        outcome.rows.length && finder.show(outcome.rows);
    }
}

export const contracts = new Contracts();
