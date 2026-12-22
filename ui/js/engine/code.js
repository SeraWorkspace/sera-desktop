import { Registry } from "../core/registry.js";

const json = (value) => JSON.stringify(value);

export class Language {
    constructor(id, title, extension) {
        this.id = id;
        this.title = title;
        this.extension = extension;
    }

    payload(args) {
        return json(args);
    }

    source() {
        return "";
    }

    get readable() {
        return false;
    }

    read() {
        return null;
    }

    cell(recipe) {
        return this.source(recipe);
    }

    chain(head, links) {
        const lines = [head, ...links];
        lines[lines.length - 1] += ";";
        return lines;
    }
}

const TOKENS = [
    ["space", /\s+|#[^\n]*|\\\n/y],
    ["text", /[rRbBuU]?("""[\s\S]*?"""|'''[\s\S]*?'''|"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*')/y],
    ["number", /-?(?:\d[\d_]*\.?[\d_]*|\.\d[\d_]*)(?:[eE][-+]?\d+)?/y],
    ["name", /[A-Za-z_]\w*/y],
    ["mark", /[()[\]{},:=.;]/y],
];

const ESCAPES = { n: "\n", t: "\t", r: "\r", 0: "\0", "\n": "" };

const CONSTANTS = new Map([
    ["True", true],
    ["False", false],
    ["None", null],
]);

const CLOSE = { "(": ")", "[": "]", "{": "}" };

function unquote(token) {
    const raw = /^[rR]/.test(token);
    const body = token.replace(/^[rRbBuU]/, "");
    const quote = body.startsWith('"""') || body.startsWith("'''") ? 3 : 1;
    const inner = body.slice(quote, -quote);
    return raw
        ? inner
        : inner.replace(/\\(u[\da-fA-F]{4}|x[\da-fA-F]{2}|[\s\S])/g, (_, code) =>
              /^[ux]/.test(code) && code.length > 1
                  ? String.fromCharCode(parseInt(code.slice(1), 16))
                  : (ESCAPES[code] ?? code),
          );
}

export class Reader {
    constructor(source) {
        this.source = source;
        this.tokens = [];
        for (let at = 0; at < source.length;) {
            const found = TOKENS.map(([kind, pattern]) => {
                pattern.lastIndex = at;
                const match = pattern.exec(source);
                return match && { kind, value: match[0], at };
            }).find(Boolean);
            if (!found) throw this.fault(at, `cannot read "${source[at]}"`);
            found.kind === "space" || this.tokens.push(found);
            at += found.value.length;
        }
        this.at = 0;
    }

    fault(at, message) {
        return new Error(`line ${this.source.slice(0, at).split("\n").length}: ${message}`);
    }

    peek(offset = 0) {
        return this.tokens[this.at + offset];
    }

    next() {
        const token = this.tokens[this.at++];
        if (!token) throw this.fault(this.source.length, "the code ends too early");
        return token;
    }

    is(value, offset = 0) {
        return this.peek(offset)?.kind !== "text" && this.peek(offset)?.value === value;
    }

    expect(value) {
        const token = this.next();
        if (token.value !== value) throw this.fault(token.at, `expected "${value}", found "${token.value}"`);
        return token;
    }

    find(module) {
        const start = this.tokens.findIndex(
            (token, i) =>
                token.kind === "name" &&
                token.value === module &&
                this.tokens[i + 1]?.value === "." &&
                this.tokens[i + 2]?.kind === "name" &&
                this.tokens[i + 3]?.value === "(",
        );
        if (start < 0) return false;
        this.at = start + 2;
        return true;
    }

    items(close, item) {
        const items = [];
        while (!this.is(close)) {
            items.push(item());
            if (!this.is(close)) this.expect(",");
        }
        this.expect(close);
        return items;
    }

    literal() {
        const token = this.next();
        if (token.kind === "text") {
            const parts = [unquote(token.value)];
            while (this.peek()?.kind === "text") parts.push(unquote(this.next().value));
            return parts.join("");
        }
        if (token.kind === "number") return Number(token.value.replace(/_/g, ""));
        if (token.kind === "name" && CONSTANTS.has(token.value)) return CONSTANTS.get(token.value);
        if (token.kind === "mark" && token.value in CLOSE) return this.nested(token);
        throw this.fault(token.at, `only literal values can be read, found "${token.value}"`);
    }

    nested(token) {
        const close = CLOSE[token.value];
        if (token.value === "{") {
            const entries = this.items(close, () => {
                const key = this.literal();
                this.expect(":");
                return [key, this.literal()];
            });
            return Object.fromEntries(entries);
        }
        return this.items(close, () => this.literal());
    }

    arguments() {
        this.expect("(");
        const positional = [];
        const keywords = {};
        this.items(")", () => {
            if (this.peek()?.kind === "name" && this.is("=", 1)) {
                const key = this.next().value;
                this.expect("=");
                keywords[key] = this.literal();
            } else {
                positional.push(this.literal());
            }
        });
        return { positional, keywords };
    }

    call() {
        const name = this.next().value;
        return { name, ...this.arguments() };
    }

    chain() {
        const head = this.call();
        const links = [];
        while (this.is(".") && this.peek(1)?.kind === "name" && this.is("(", 2)) {
            this.next();
            links.push(this.call());
        }
        return { head, links };
    }
}

const MODULE = /^\s*import\s+seraplot\s+as\s+(\w+)/m;

export class Python extends Language {
    get readable() {
        return true;
    }

    read(source) {
        const reader = new Reader(source);
        const module = source.match(MODULE)?.[1] ?? "seraplot";
        if (![module, "sp", "seraplot"].some((name) => reader.find(name)))
            throw new Error("no SeraPlot chart call such as sp.bar(…) was found");
        const { head, links } = reader.chain();
        const [title, ...rest] = head.positional;
        if (rest.length) throw new Error(`${head.name} takes its title as the only positional value`);
        return {
            family: head.name,
            kwargs: title === undefined ? head.keywords : { title, ...head.keywords },
            methods: links.map(({ name, keywords }) => ({ name, args: keywords })),
        };
    }

    literal(value) {
        if (value === null || value === undefined) return "None";
        if (typeof value === "boolean") return value ? "True" : "False";
        if (Array.isArray(value)) return `[${value.map((item) => this.literal(item)).join(", ")}]`;
        if (typeof value === "object")
            return `{${Object.entries(value)
                .map(([key, item]) => `${json(key)}: ${this.literal(item)}`)
                .join(", ")}}`;
        return json(value);
    }

    keywords(args) {
        return Object.entries(args).map(([key, value]) => `${key}=${this.literal(value)}`);
    }

    lines({ family, kwargs, methods }, ending) {
        const { title, ...rest } = kwargs;
        const head = [title !== undefined && this.literal(title), ...this.keywords(rest)].filter(Boolean);
        return [
            "import seraplot as sp",
            "",
            "chart = (",
            `    sp.${family}(${head.join(", ")})`,
            ...methods.map(({ name, args }) => `    .${name}(${this.keywords(args).join(", ")})`),
            ")",
            ending,
        ];
    }

    source(recipe) {
        return [...this.lines(recipe, 'chart.save("chart.html")'), ""].join("\n");
    }

    cell(recipe) {
        return this.lines(recipe, "chart").join("\n");
    }
}

export class JavaScript extends Language {
    payload(args) {
        return `JSON.stringify(${json(args)})`;
    }

    source({ family, kwargs, methods }) {
        return [
            'const seraplot = require("seraplot");',
            "",
            ...this.chain(
                `const chart = seraplot.call(${json(family)}, ${this.payload(kwargs)})`,
                methods.map(({ name, args }) => `    .call(${json(name)}, ${this.payload(args)})`),
            ),
            'chart.save("chart.html");',
            "",
        ].join("\n");
    }
}

export class CSharp extends Language {
    payload(args) {
        return `"""${json(args)}"""`;
    }

    source({ family, kwargs, methods }) {
        return [
            "using SeraPlot;",
            "",
            ...this.chain(
                `var chart = Api.Call(${json(family)}, ${this.payload(kwargs)})`,
                methods.map(({ name, args }) => `    .Call(${json(name)}, ${this.payload(args)})`),
            ),
            'chart.Save("chart.html");',
            "",
        ].join("\n");
    }
}

export class Cpp extends Language {
    payload(args) {
        return `R"json(${json(args)})json"`;
    }

    source({ family, kwargs, methods }) {
        return [
            "#include <seraplot.g.h>",
            "#include <chart.hpp>",
            "",
            "int main() {",
            `    seraplot::Chart chart(seraplot::callByName(${json(family)}, ${this.payload(kwargs)}));`,
            ...methods.map(({ name, args }) => `    chart.call(${json(name)}, ${this.payload(args)});`),
            '    chart.save("chart.html");',
            "}",
            "",
        ].join("\n");
    }
}

export class Java extends Language {
    payload(args) {
        return json(json(args));
    }

    source({ family, kwargs, methods }) {
        return [
            "import io.github.feur25.seraplot.Api;",
            "import io.github.feur25.seraplot.Chart;",
            "",
            "public class SeraChart {",
            "    public static void main(String[] args) {",
            `        try (Chart chart = Api.call(${json(family)}, ${this.payload(kwargs)})) {`,
            ...methods.map(
                ({ name, args: values }) => `            chart.call(${json(name)}, ${this.payload(values)});`,
            ),
            '            chart.save("chart.html");',
            "        }",
            "    }",
            "}",
            "",
        ].join("\n");
    }
}

export const languages = new Registry();

languages.register(new Python("python", "Python", "py"));
languages.register(new JavaScript("javascript", "JavaScript", "js"));
languages.register(new CSharp("csharp", "C#", "cs"));
languages.register(new Cpp("cpp", "C++", "cpp"));
languages.register(new Java("java", "Java", "java"));
