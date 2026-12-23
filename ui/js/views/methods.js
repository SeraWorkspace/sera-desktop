import { h, icon } from "../core/dom.js";
import { store } from "../core/store.js";
import { draggable, droppable, movable } from "../layout/sortable.js";
import { effects } from "../engine/effects.js";
import { families } from "../engine/families.js";
import { methods, words } from "../engine/methods.js";
import { input } from "./inputs.js";

const GROUP = "method";
const UNGROUPED = "More";
const state = { query: "", here: true, open: new Set() };

const calls = () => store.chart.methods ?? [];

function save(next) {
    store.setChart({ methods: next });
}

function change(index, patch) {
    save(calls().map((call, at) => (at === index ? { ...call, ...patch } : call)));
}

function move(from, to) {
    const next = [...calls()];
    const [call] = next.splice(from, 1);
    next.splice(Math.max(0, Math.min(to, next.length)), 0, call);
    save(next);
}

function assign(index, param, raw) {
    const args = { ...calls()[index].args };
    param.empty(raw) ? delete args[param.name] : (args[param.name] = param.parse(raw));
    change(index, { args });
}

function add(method) {
    save([...calls(), { name: method.id, enabled: true, args: method.sample }]);
}

function shown(param) {
    return param.fallback === null ? (param.optional ? "optional" : "") : String(param.show(param.fallback));
}

function field(param, value, index) {
    const flag = param.input === "checkbox";
    return h(
        `label.field${flag ? ".flag" : ""}`,
        { title: param.doc || `${param.name} · ${param.type}` },
        h("span", {}, words(param.name), !param.optional && h("em", {}, "required")),
        input(param, value, {
            label: words(param.name),
            placeholder: shown(param),
            onchange: (raw) => assign(index, param, raw),
        }),
    );
}

function tool(name, title, onclick) {
    return h("button.method-tool", { type: "button", title, "aria-label": title, onclick }, icon(name));
}

function card(call, index, total) {
    const method = methods.get(call.name);
    if (!method) return null;
    const touched = JSON.stringify(call.args ?? {}) !== JSON.stringify(method.sample);
    const grip = h("span.method-grip", { title: "Drag to reorder" }, icon("grip"));
    const node = h(
        "li.method",
        {
            className: `method${call.enabled === false ? " off" : ""}`,
            dataset: { index: String(index) },
            tabIndex: 0,
            "aria-label": `${method.title}, step ${index + 1} of ${total}`,
        },
        h(
            "div.method-head",
            {},
            grip,
            h("input", {
                type: "checkbox",
                checked: call.enabled !== false,
                title: "Apply this method",
                "aria-label": `Apply ${method.title}`,
                onchange: (e) => change(index, { enabled: e.target.checked }),
            }),
            h("strong", { title: method.doc }, method.title),
            h("span.method-step", { title: "Applied in this order" }, `${index + 1}/${total}`),
            touched && tool("reset", `Reset ${method.title}`, () => change(index, { args: method.sample })),
            tool("x", `Remove ${method.title}`, () => save(calls().filter((_, at) => at !== index))),
        ),
        method.params.length > 0 &&
            h(
                "div.fields",
                {},
                method.params.map((param) => field(param, call.args?.[param.name], index)),
            ),
    );
    draggable(node, GROUP, String(index), grip);
    movable(
        node,
        new Map([
            ["Alt+ArrowUp", () => move(index, index - 1)],
            ["Alt+ArrowDown", () => move(index, index + 1)],
        ]),
        () => document.querySelector(".methods > .method:focus-within, .methods > .method"),
    );
    return node;
}

function applied() {
    const list = calls();
    const node = h(
        "ol.methods",
        { "aria-label": "Applied chart methods" },
        list.map((call, index) => card(call, index, list.length)),
    );
    droppable(node, GROUP, ".method", "y", (id, at) => {
        const from = Number(id);
        move(from, at > from ? at - 1 : at);
    });
    return node;
}

function measured() {
    const family = families.get(store.chart.family);
    const variant = family?.variant(store.chart);
    if (!variant) return null;
    effects.measure(family, variant);
    return effects.get(family, variant);
}

function option(method, found) {
    const used = calls().filter((call) => call.name === method.id).length;
    const idle = found && !found.has(method.id);
    return h(
        "button.method-option",
        {
            type: "button",
            className: `method-option${idle ? " idle" : ""}`,
            title: [method.doc, method.aliases.length && `Also: ${method.aliases.join(", ")}`]
                .filter(Boolean)
                .join("\n\n"),
            onclick: () => add(method),
        },
        icon("plus"),
        h("span.method-name", {}, method.title),
        h("span.method-summary", {}, method.summary),
        used > 0 && h("span.method-used", { title: `Applied ${used}×` }, String(used)),
    );
}

function section(title, list, found, searching, all) {
    const here = found && list.filter((method) => found.has(method.id)).length;
    return h(
        "details.method-group",
        {
            open: searching || state.open.has(title),
            ontoggle: (e) => searching || (e.target.open ? state.open.add(title) : state.open.delete(title)),
        },
        h(
            "summary",
            {},
            icon("chevron"),
            h("span", {}, title),
            h(
                "small",
                { title: found ? `${here} of the ${all} ${title} methods change this chart` : undefined },
                found ? `${here} of ${all}` : String(all),
            ),
        ),
        h(
            "div.method-options",
            {},
            list.map((method) => option(method, found)),
        ),
    );
}

function browser(found) {
    const terms = state.query.toLowerCase().replace(/_/g, " ").split(/\s+/).filter(Boolean);
    const searching = terms.length > 0;
    const matching = methods.all().filter((method) => method.matches(terms));
    const sizes = Map.groupBy(matching, (method) => method.group || UNGROUPED);
    const list = matching.filter((method) => !(state.here && found) || found.has(method.id));
    const groups = [...Map.groupBy(list, (method) => method.group || UNGROUPED)].sort(
        ([a, x], [b, y]) => y.length - x.length || a.localeCompare(b),
    );
    const redraw = (node) => {
        const next = browser(found);
        node.closest(".method-browser").replaceWith(next);
        return next;
    };
    const search = h("input", {
        type: "search",
        value: state.query,
        placeholder: `Search ${methods.all().length} chart methods`,
        "aria-label": "Search chart methods",
        oninput: (e) => {
            state.query = e.target.value;
            const field = redraw(e.target).querySelector("input[type=search]");
            field.focus();
            field.setSelectionRange(field.value.length, field.value.length);
        },
    });
    return h(
        "div.method-browser",
        {},
        h("label.method-search", {}, icon("search"), search),
        h(
            "div.method-filter",
            {},
            h(
                "label",
                { title: "Hide the methods that leave this chart unchanged" },
                h("input", {
                    type: "checkbox",
                    checked: state.here,
                    onchange: (e) => {
                        state.here = e.target.checked;
                        redraw(e.target);
                    },
                }),
                "Only what changes this chart",
            ),
            h("small", {}, found ? `${found.size} of ${methods.all().length}` : "measuring…"),
        ),
        groups.length
            ? groups.map(([title, items]) => section(title, items, found, searching, sizes.get(title).length))
            : h("p.method-none", {}, "No chart method matches"),
    );
}

export function methodPanel() {
    if (methods.all().length === 0) return [];
    const list = calls();
    return [
        h(
            "div.section-title.method-title",
            {},
            h("span", {}, "Chart methods"),
            list.length > 0 &&
                h("button.method-clear", { type: "button", onclick: () => save([]) }, `Clear ${list.length}`),
        ),
        list.length > 0 && applied(),
        browser(measured()),
    ];
}
