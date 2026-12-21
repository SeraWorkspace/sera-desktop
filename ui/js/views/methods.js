import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { methods, words } from "../engine/methods.js";

const calls = () => store.chart.methods ?? [];

function save(next) {
    store.setChart({ methods: next });
}

function change(index, patch) {
    save(calls().map((call, at) => (at === index ? { ...call, ...patch } : call)));
}

function assign(index, param, raw) {
    const args = { ...calls()[index].args };
    param.empty(raw) ? delete args[param.name] : (args[param.name] = param.parse(raw));
    change(index, { args });
}

function field(param, value, index) {
    const checkbox = param.input === "checkbox";
    const input = h("input", {
        type: param.input,
        step: param.input === "number" ? "any" : undefined,
        value: checkbox ? undefined : param.show(value),
        checked: checkbox ? Boolean(value) : undefined,
        placeholder: param.optional ? "optional" : "",
        [checkbox ? "onchange" : "oninput"]: (e) => assign(index, param, checkbox ? e.target.checked : e.target.value),
    });
    return h(`label.field${checkbox ? ".flag" : ""}`, { title: param.doc }, h("span", {}, words(param.name)), input);
}

function card(call, index) {
    const method = methods.get(call.name);
    if (!method) return null;
    return h(
        "li.method",
        { className: `method${call.enabled === false ? " off" : ""}` },
        h(
            "div.method-head",
            {},
            h("input", {
                type: "checkbox",
                checked: call.enabled !== false,
                title: "Apply this method",
                onchange: (e) => change(index, { enabled: e.target.checked }),
            }),
            h("strong", { title: method.doc }, method.title),
            h(
                "button.close",
                {
                    title: "Remove",
                    "aria-label": `Remove ${method.title}`,
                    onclick: () => save(calls().filter((_, at) => at !== index)),
                },
                icon("x"),
            ),
        ),
        method.params.length > 0 &&
            h(
                "div.fields",
                {},
                method.params.map((param) => field(param, call.args?.[param.name], index)),
            ),
    );
}

function picker() {
    const all = methods.all();
    const titles = new Map(all.map((method) => [method.title.toLowerCase(), method.id]));
    const input = h("input", {
        list: "method-list",
        placeholder: `Add a method… (${all.length})`,
        "aria-label": "Add a chart method",
        onchange: (e) => {
            const id = titles.get(e.target.value.trim().toLowerCase()) ?? e.target.value.trim();
            if (!methods.has(id)) return;
            e.target.value = "";
            e.target.blur();
            save([...calls(), { name: id, enabled: true, args: {} }]);
        },
    });
    return h(
        "div.method-add",
        {},
        icon("plus"),
        input,
        h(
            "datalist",
            { id: "method-list" },
            all.map((method) => h("option", { value: method.title }, method.doc)),
        ),
    );
}

export function methodPanel() {
    if (methods.all().length === 0) return [];
    return [h("div.section-title", {}, "Methods"), h("ul.methods", {}, calls().map(card)), picker()];
}
