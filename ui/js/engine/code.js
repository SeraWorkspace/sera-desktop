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

    chain(head, links) {
        const lines = [head, ...links];
        lines[lines.length - 1] += ";";
        return lines;
    }
}

export class Python extends Language {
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

    source({ family, kwargs, methods }) {
        const { title, ...rest } = kwargs;
        const head = [title !== undefined && this.literal(title), ...this.keywords(rest)].filter(Boolean);
        return [
            "import seraplot as sp",
            "",
            "chart = (",
            `    sp.${family}(${head.join(", ")})`,
            ...methods.map(({ name, args }) => `    .${name}(${this.keywords(args).join(", ")})`),
            ")",
            'chart.save("chart.html")',
            "",
        ].join("\n");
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
