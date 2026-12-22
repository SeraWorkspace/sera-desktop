import { h } from "../core/dom.js";
import { markdown } from "../core/markdown.js";

const ANSI = /\x1b\[[0-9;]*[A-Za-z]/g;
const FRAME =
    "<style>html,body{margin:0;background:#fff}</style><script>addEventListener('load',()=>new ResizeObserver(()=>parent.postMessage({seraHeight:document.body.scrollHeight},'*')).observe(document.body))</script>";

const text = (value) => [value ?? ""].flat().join("");

const frames = new Set();

window.addEventListener("message", (event) => {
    const frame = [...frames].find((f) => f.contentWindow === event.source);
    if (!frame) return frames.forEach((f) => f.isConnected || frames.delete(f));
    const height = Number(event.data?.seraHeight);
    if (height > 0) frame.style.height = `${Math.min(height + 4, 2400)}px`;
});

function framed(html) {
    const frame = h("iframe.output-frame", { sandbox: "allow-scripts", title: "Cell output" });
    frame.srcdoc = FRAME + html;
    frames.add(frame);
    return frame;
}

const MIMES = [
    ["text/html", (value) => framed(text(value))],
    ["image/svg+xml", (value) => framed(text(value))],
    ["image/png", (value) => h("img.output-image", { src: `data:image/png;base64,${text(value).trim()}`, alt: "" })],
    ["image/jpeg", (value) => h("img.output-image", { src: `data:image/jpeg;base64,${text(value).trim()}`, alt: "" })],
    [
        "text/markdown",
        (value) => {
            const node = h("div.output-markdown.markdown", { translate: "no" });
            node.innerHTML = markdown(text(value));
            return node;
        },
    ],
    ["text/plain", (value) => h("pre.output-text", {}, text(value).replace(ANSI, ""))],
];

function rich(data = {}) {
    const found = MIMES.find(([mime]) => mime in data);
    return found ? found[1](data[found[0]]) : null;
}

const KINDS = new Map([
    ["stream", (output) => h(`pre.output-text.${output.name}`, {}, text(output.text).replace(ANSI, ""))],
    ["display_data", (output) => rich(output.data)],
    ["execute_result", (output) => rich(output.data)],
    [
        "error",
        (output) =>
            h(
                "pre.output-text.error",
                {},
                (output.traceback?.length ? output.traceback.join("\n") : `${output.ename}: ${output.evalue}`).replace(
                    ANSI,
                    "",
                ),
            ),
    ],
]);

export function render(output) {
    return KINDS.get(output.output_type)?.(output) ?? null;
}
