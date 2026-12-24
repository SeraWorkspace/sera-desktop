import { Bus } from "../core/bus.js";
import { call, dialog } from "../core/ipc.js";
import { Registry } from "../core/registry.js";
import { store } from "../core/store.js";
import { toasts } from "../views/toast.js";
import { finder } from "./find.js";

const DELAY = 250;
const FILTERS = [{ name: "Data contract", extensions: ["json"] }];

export class Field {
    constructor({ name, label, hint = "" }) {
        this.name = name;
        this.label = label;
        this.hint = hint;
        this.kind = "text";
    }

    read(text) {
        return text.trim() || undefined;
    }

    show(value) {
        return value === undefined || value === null ? "" : String(value);
    }
}

class NumberField extends Field {
    constructor(options) {
        super(options);
        this.kind = "number";
    }

    read(text) {
        return text.trim() === "" ? undefined : Number(text);
    }
}

class ListField extends Field {
    constructor(options) {
        super(options);
        this.kind = "list";
    }

    read(text) {
        const values = text.split(",").map((value) => value.trim());

        return values.filter(Boolean);
    }

    show(value) {
        return Array.isArray(value) ? value.join(", ") : super.show(value);
    }
}

class KindField extends Field {
    constructor(options) {
        super(options);
        this.kind = "kind";
    }
}

export class RuleForm {
    constructor({ id, fields = [], describe }) {
        this.id = id;
        this.fields = fields;
        this.describe = describe;
    }
}

const bound = (p) => {
    const parts = [p.min !== undefined && `≥ ${p.min}`, p.max !== undefined && `≤ ${p.max}`];

    return parts.filter(Boolean).join(" and ") || "any value";
};

const missing = (p) => {
    if (!p.share) return "no missing cell";

    return `at most ${Math.round(p.share * 100)} % missing`;
};

const SHARE = new NumberField({
    name: "share",
    label: "Missing share allowed",
    hint: "0 to 1",
});

const EXPRESSION = new Field({
    name: "expression",
    label: "Expression",
    hint: "row.revenue >= row.cost",
});

const MIN = new NumberField({ name: "min", label: "Min" });
const MAX = new NumberField({ name: "max", label: "Max" });

const FORMS = [
    {
        id: "kind",
        fields: [new KindField({ name: "kind", label: "Type" })],
        describe: (p) => p.kind ?? "any type",
    },
    {
        id: "range",
        fields: [MIN, MAX],
        describe: bound,
    },
    {
        id: "nulls",
        fields: [SHARE],
        describe: missing,
    },
    {
        id: "unique",
        describe: () => "no repeated value",
    },
    {
        id: "allowed",
        fields: [new ListField({ name: "values", label: "Values", hint: "comma separated" })],
        describe: (p) => (p.values ?? []).join(", "),
    },
    {
        id: "fresh",
        fields: [new NumberField({ name: "days", label: "Days" })],
        describe: (p) => `newest date at most ${p.days ?? "?"} days old`,
    },
    {
        id: "rows",
        fields: [MIN, MAX],
        describe: (p) => `${bound(p)} rows`,
    },
    {
        id: "expression",
        fields: [EXPRESSION],
        describe: (p) => p.expression ?? "",
    },
];

export const forms = new Registry();

FORMS.forEach((form) => forms.register(new RuleForm(form)));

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
        const failed = (error) => this.open() && toasts.error(error);
        const run = () => this.load(reason).catch(failed);

        clearTimeout(this.#timer);
        this.#timer = setTimeout(run, DELAY);
    }

    open() {
        return store.datasets.some((d) => d.id === store.active);
    }

    prune() {
        const open = new Set(store.datasets.map((d) => d.id));
        const closed = [...this.status.keys()].filter((id) => !open.has(id));

        closed.forEach((id) => this.status.delete(id));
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

        this.contract = found.contract;
        this.exists = found.exists;
        this.file = found.file;

        if (same && reason !== "check") return this.emit("change");

        await this.check(reason, ticket);
    }

    async check(reason = "check", ticket = ++this.#ticket) {
        const id = store.active;

        if (id === null) return;

        const report = await call("contracts.check", { id, reason });
        const history = report.exists ? await call("contracts.history", { id }) : [];

        if (ticket !== this.#ticket) return;

        this.report = report;
        this.history = history;

        if (report.exists) this.status.set(id, report.passed);
        else this.status.delete(id);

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
        if (outcome.rows.length) finder.show(outcome.rows);
    }
}

export const contracts = new Contracts();
