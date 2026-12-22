const ESCAPES = [
    [/&/g, "&amp;"],
    [/</g, "&lt;"],
    [/>/g, "&gt;"],
    [/"/g, "&quot;"],
];

const INLINE = [
    [/`([^`]+)`/g, "<code>$1</code>"],
    [/\*\*([^*]+)\*\*/g, "<strong>$1</strong>"],
    [/__([^_]+)__/g, "<strong>$1</strong>"],
    [/\*([^*]+)\*/g, "<em>$1</em>"],
    [/\b_([^_]+)_\b/g, "<em>$1</em>"],
    [/\[([^\]]+)\]\((https?:\/\/[^)\s]+)\)/g, '<a href="$2" target="_blank" rel="noreferrer">$1</a>'],
];

const BLOCKS = [
    [/^(#{1,6})\s+(.*)$/, (m) => `<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`],
    [/^\s*([-*_])(\s*\1){2,}\s*$/, () => "<hr>"],
    [/^>\s?(.*)$/, (m) => `<blockquote>${inline(m[1])}</blockquote>`],
];

const LISTS = [
    [/^\s*[-*+]\s+(.*)$/, "ul"],
    [/^\s*\d+[.)]\s+(.*)$/, "ol"],
];

export const escape = (text) => ESCAPES.reduce((out, [pattern, value]) => out.replace(pattern, value), text);

const inline = (text) => INLINE.reduce((out, [pattern, value]) => out.replace(pattern, value), escape(text));

function list(lines, at) {
    const [pattern, tag] = LISTS.find(([pattern]) => pattern.test(lines[at]));
    const items = [];
    while (at < lines.length && pattern.test(lines[at]))
        items.push(`<li>${inline(lines[at++].match(pattern)[1])}</li>`);
    return [`<${tag}>${items.join("")}</${tag}>`, at];
}

function fence(lines, at) {
    const code = [];
    at++;
    while (at < lines.length && !lines[at].startsWith("```")) code.push(lines[at++]);
    return [`<pre><code>${escape(code.join("\n"))}</code></pre>`, at + 1];
}

function paragraph(lines, at) {
    const text = [];
    while (at < lines.length && lines[at].trim() && !starts(lines[at])) text.push(lines[at++]);
    return [`<p>${inline(text.join(" "))}</p>`, at];
}

const starts = (line) =>
    line.startsWith("```") ||
    BLOCKS.some(([pattern]) => pattern.test(line)) ||
    LISTS.some(([pattern]) => pattern.test(line));

function block(lines, at) {
    const line = lines[at];
    if (!line.trim()) return ["", at + 1];
    if (line.startsWith("```")) return fence(lines, at);
    const found = BLOCKS.find(([pattern]) => pattern.test(line));
    if (found) return [found[1](line.match(found[0])), at + 1];
    if (LISTS.some(([pattern]) => pattern.test(line))) return list(lines, at);
    return paragraph(lines, at);
}

export function markdown(text) {
    const lines = text.replace(/\r\n?/g, "\n").split("\n");
    const html = [];
    let at = 0;
    while (at < lines.length) {
        const [piece, next] = block(lines, at);
        html.push(piece);
        at = next;
    }
    return html.join("\n");
}
