import { Registry } from "../core/registry.js";

const words = (list) => `\\b(?:${list.split(" ").join("|")})\\b`;

const NUMBER = "\\b(?:0[xX][\\da-fA-F_]+|0[bB][01_]+|\\d[\\d_]*(?:\\.\\d*)?(?:[eE][+-]?\\d+)?j?)\\b";
const CALL = "\\b[A-Za-z_]\\w*(?=\\s*\\()";

export class Grammar {
    constructor(id, rules) {
        this.id = id;
        this.kinds = rules.map(([kind]) => kind);
        this.pattern = new RegExp(rules.map(([, source]) => `(${source})`).join("|"), "gm");
    }

    tokens(code) {
        const found = [];
        let at = 0;
        for (const match of code.matchAll(this.pattern)) {
            if (!match[0]) continue;
            match.index > at && found.push([null, code.slice(at, match.index)]);
            found.push([this.kinds[match.slice(1).findIndex((group) => group !== undefined)], match[0]]);
            at = match.index + match[0].length;
        }
        at < code.length && found.push([null, code.slice(at)]);
        return found;
    }

    paint(code) {
        const fragment = document.createDocumentFragment();
        this.tokens(code).forEach(([kind, text]) => {
            if (!kind) return fragment.append(text);
            const span = document.createElement("span");
            span.className = `tok-${kind}`;
            span.textContent = text;
            fragment.append(span);
        });
        return fragment;
    }
}

export const grammars = new Registry();

grammars.register(
    new Grammar("python", [
        ["comment", "#[^\\n]*"],
        [
            "string",
            "[rRbBfFuU]{0,2}(?:\"\"\"[\\s\\S]*?(?:\"\"\"|(?![\\s\\S]))|'''[\\s\\S]*?(?:'''|(?![\\s\\S]))|\"(?:\\\\.|[^\"\\\\\\n])*\"?|'(?:\\\\.|[^'\\\\\\n])*'?)",
        ],
        ["decorator", "@[\\w.]+"],
        [
            "keyword",
            words(
                "False None True and as assert async await break class continue def del elif else except finally for from global if import in is lambda nonlocal not or pass raise return try while with yield match case",
            ),
        ],
        [
            "builtin",
            words(
                "self cls print len range list dict set tuple int float str bool bytes sum min max abs sorted reversed enumerate zip map filter open isinstance type round any all iter next super show rows df table_path",
            ),
        ],
        ["number", NUMBER],
        ["call", CALL],
    ]),
);

grammars.register(
    new Grammar("rhai", [
        ["comment", "//[^\\n]*|/\\*[\\s\\S]*?(?:\\*/|(?![\\s\\S]))"],
        ["string", "\"(?:\\\\.|[^\"\\\\])*\"?|`[^`]*`?|'(?:\\\\.|[^'\\\\])'"],
        [
            "keyword",
            words(
                "let const if else switch while loop for in do until break continue return throw try catch fn private import export as true false this",
            ),
        ],
        ["builtin", words("table row print debug")],
        ["number", NUMBER],
        ["call", CALL],
    ]),
);

grammars.register(
    new Grammar("markdown", [
        ["code", "```[\\s\\S]*?(?:```|(?![\\s\\S]))|`[^`\\n]*`"],
        ["heading", "^#{1,6} [^\\n]*"],
        ["strong", "\\*\\*[^*\\n]+\\*\\*|__[^_\\n]+__"],
        ["emphasis", "\\*[^*\\n]+\\*|\\b_[^_\\n]+_\\b"],
        ["link", "!?\\[[^\\]\\n]*\\]\\([^)\\n]*\\)"],
        ["keyword", "^[ \\t]*(?:[-*+]|\\d+\\.|>) "],
    ]),
);

export function painted(area, language) {
    const grammar = grammars.get(language);
    const paint = document.createElement("pre");
    paint.className = "code-paint";
    paint.setAttribute("aria-hidden", "true");
    const sync = () => {
        paint.scrollTop = area.scrollTop;
        paint.scrollLeft = area.scrollLeft;
    };
    const refresh = () => {
        paint.replaceChildren(grammar.paint(`${area.value}\n`));
        sync();
    };
    area.classList.add("code-input");
    area.addEventListener("input", refresh);
    area.addEventListener("scroll", sync);
    area.repaint = refresh;
    refresh();
    return paint;
}
