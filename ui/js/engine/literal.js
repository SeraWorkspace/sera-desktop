const CONSTANTS = new Map([
    ["True", true],
    ["False", false],
    ["None", null],
]);

const CLOSERS = new Map([
    ["[", "]"],
    ["(", ")"],
]);

const ESCAPES = new Map([
    ["n", "\n"],
    ["t", "\t"],
]);

const NUMBER = /^-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?/;
const WORD = /^[A-Za-z_]\w*/;

export class Reader {
    constructor(source) {
        this.source = source;
        this.at = 0;
    }

    get next() {
        return this.source[this.at];
    }

    rest() {
        return this.source.slice(this.at);
    }

    skip() {
        while (/\s/.test(this.next ?? "")) this.at++;
        return this;
    }

    fail(what) {
        throw new Error(`expected ${what} at ${this.at}: ${this.rest().slice(0, 24)}`);
    }

    eat(text) {
        this.skip();
        if (!this.rest().startsWith(text)) this.fail(text);
        this.at += text.length;
    }

    match(pattern) {
        const found = pattern.exec(this.skip().rest());
        found && (this.at += found[0].length);
        return found?.[0];
    }

    text() {
        const quote = this.next;
        let out = "";
        this.at++;
        while (this.next !== quote) {
            if (this.next === undefined) this.fail(quote);
            const escaped = this.next === "\\";
            escaped && this.at++;
            out += escaped ? (ESCAPES.get(this.next) ?? this.next) : this.next;
            this.at++;
        }
        this.at++;
        return out;
    }

    items(close, item) {
        const out = [];
        this.at++;
        while (this.skip().next !== close) {
            out.push(item());
            this.skip().next === "," ? this.at++ : this.next === close || this.fail(`, or ${close}`);
        }
        this.at++;
        return out;
    }

    value() {
        const start = this.skip().next;
        if (start === '"' || start === "'") return this.text();
        if (CLOSERS.has(start)) return this.items(CLOSERS.get(start), () => this.value());
        if (start === "{") return Object.fromEntries(this.items("}", () => this.pair()));
        const number = this.match(NUMBER);
        if (number !== undefined) return Number(number);
        const word = this.match(WORD);
        return CONSTANTS.has(word) ? CONSTANTS.get(word) : this.fail("a value");
    }

    pair() {
        const key = this.value();
        this.eat(":");
        return [key, this.value()];
    }

    argument() {
        const keyword = /^([A-Za-z_]\w*)\s*=(?!=)/.exec(this.skip().rest());
        if (!keyword) return [null, this.value()];
        this.at += keyword[0].length;
        return [keyword[1], this.value()];
    }
}

export function invocation(source) {
    const code = source.replace(/^\s*(?:import|from)\b.*$/gm, (line) => " ".repeat(line.length));
    const head = /([A-Za-z_][\w.]*)\s*\(/.exec(code);
    if (!head) return null;
    const reader = new Reader(source);
    reader.at = head.index + head[0].length - 1;
    const args = reader.items(")", () => reader.argument());
    return {
        name: head[1].split(".").pop(),
        args: args.filter(([key]) => key === null).map(([, value]) => value),
        kwargs: Object.fromEntries(args.filter(([key]) => key !== null)),
    };
}
