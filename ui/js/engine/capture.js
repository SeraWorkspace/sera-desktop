const SETTLE = 900;
const TIMEOUT = 15000;

function agent() {
    const area = (node) => {
        const box = node.getBoundingClientRect();
        return box.width * box.height;
    };
    const nested = (root) => [
        root,
        ...[...root.querySelectorAll("iframe")].flatMap((frame) => {
            try {
                return frame.contentDocument ? nested(frame.contentDocument) : [];
            } catch {
                return [];
            }
        }),
    ];
    const largest = (selector, deep = false) =>
        (deep ? nested(document) : [document])
            .flatMap((root) => [...root.querySelectorAll(selector)])
            .sort((a, b) => area(b) - area(a))[0];
    const styles = () =>
        [...document.styleSheets]
            .flatMap((sheet) => {
                try {
                    return [...sheet.cssRules].map((rule) => rule.cssText);
                } catch {
                    return [];
                }
            })
            .join("\n");
    let fallback = "#ffffff";
    const background = (node) => {
        for (let at = node; at; at = at.parentElement) {
            const color = getComputedStyle(at).backgroundColor;
            if (color !== "rgba(0, 0, 0, 0)" && color !== "transparent") return color;
        }
        return fallback;
    };
    const vector = (svg, copy = svg.cloneNode(true), extra = "") => {
        const box = svg.getBoundingClientRect();
        copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
        copy.setAttribute("width", String(Math.round(box.width)));
        copy.setAttribute("height", String(Math.round(box.height)));
        const style = document.createElementNS("http://www.w3.org/2000/svg", "style");
        style.textContent = styles() + extra;
        const ground = document.createElementNS("http://www.w3.org/2000/svg", "rect");
        ground.setAttribute("width", "100%");
        ground.setAttribute("height", "100%");
        ground.setAttribute("fill", background(svg));
        copy.prepend(style, ground);
        return { text: new XMLSerializer().serializeToString(copy), width: box.width, height: box.height };
    };
    const drawn = (svg, canvas) => canvas && (!svg || area(canvas) >= area(svg));
    const raster = async (svg, canvas, scale) => {
        const out = document.createElement("canvas");
        const context = out.getContext("2d");
        if (drawn(svg, canvas)) {
            out.width = canvas.width;
            out.height = canvas.height;
            context.fillStyle = background(canvas);
            context.fillRect(0, 0, out.width, out.height);
            context.drawImage(canvas, 0, 0);
            return out.toDataURL("image/png");
        }
        const { text, width, height } = vector(svg);
        const image = new Image();
        image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
        await image.decode();
        out.width = Math.round(width * scale);
        out.height = Math.round(height * scale);
        context.drawImage(image, 0, 0, out.width, out.height);
        return out.toDataURL("image/png");
    };
    const page = async (svg, canvas, scale) => {
        if (!drawn(svg, canvas)) return vector(svg).text;
        const { width, height } = canvas.getBoundingClientRect();
        const image = await raster(svg, canvas, scale);
        return `<svg xmlns="http://www.w3.org/2000/svg" width="${Math.round(width)}" height="${Math.round(height)}"><image href="${image}" width="${Math.round(width)}" height="${Math.round(height)}"/></svg>`;
    };
    const MOTION = [
        "opacity",
        "transform",
        "transform-origin",
        "transform-box",
        "fill",
        "fill-opacity",
        "stroke",
        "stroke-opacity",
        "stroke-dasharray",
        "stroke-dashoffset",
        "visibility",
    ];
    const still = (svg) => {
        const copy = svg.cloneNode(true);
        const targets = [copy, ...copy.querySelectorAll("*")];
        [svg, ...svg.querySelectorAll("*")].forEach((node, at) => {
            const style = getComputedStyle(node);
            MOTION.forEach((name) => targets[at].style?.setProperty(name, style.getPropertyValue(name)));
        });
        return vector(svg, copy, "*{animation:none!important;transition:none!important}");
    };
    const grab = (canvas) => {
        const out = document.createElement("canvas");
        out.width = canvas.width;
        out.height = canvas.height;
        const context = out.getContext("2d");
        context.fillStyle = background(canvas);
        context.fillRect(0, 0, out.width, out.height);
        context.drawImage(canvas, 0, 0);
        return context.getImageData(0, 0, out.width, out.height);
    };
    const pixels = async ({ text, width, height }) => {
        const image = new Image();
        image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
        await image.decode();
        const out = document.createElement("canvas");
        out.width = Math.round(width);
        out.height = Math.round(height);
        const context = out.getContext("2d");
        context.drawImage(image, 0, 0, out.width, out.height);
        return context.getImageData(0, 0, out.width, out.height);
    };
    const frames = async (svg, canvas, scale, { motion: { count, fps, spin } }) => {
        const painted = drawn(svg, canvas);
        spin && painted && document.dispatchEvent(new KeyboardEvent("keydown", { key: " ", bubbles: true }));
        const shots = [];
        for (let at = 0; at < count; at++) {
            shots.push(painted ? grab(canvas) : still(svg));
            await new Promise((resolve) => setTimeout(resolve, 1000 / fps));
        }
        const out = [];
        for (const shot of shots) out.push(painted ? shot : await pixels(shot));
        return out;
    };
    const used = (svg) =>
        [...svg.ownerDocument.styleSheets]
            .flatMap((sheet) => {
                try {
                    return [...sheet.cssRules];
                } catch {
                    return [];
                }
            })
            .filter((rule) => {
                try {
                    return rule.selectorText && svg.querySelector(rule.selectorText);
                } catch {
                    return false;
                }
            })
            .map((rule) => rule.cssText)
            .join("");
    const probe = document.createElement("canvas").getContext("2d");
    const luminance = (color) => {
        probe.fillStyle = "#000";
        probe.fillStyle = color;
        const hex = probe.fillStyle.startsWith("#") ? probe.fillStyle : "#000000";
        const [r, g, b] = [1, 3, 5]
            .map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
            .map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
    };
    const contrast = (a, b) => {
        const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
        return (light + 0.05) / (dark + 0.05);
    };
    const tint = (svg, copy, { ink, ground, legible }) => {
        const texts = [...copy.querySelectorAll("text")];
        [...svg.querySelectorAll("text")].forEach((text, at) => {
            contrast(getComputedStyle(text).fill, ground) < legible && texts[at].style.setProperty("fill", ink);
        });
    };
    const square = (svg, { pad, chrome }) => {
        const matrix = svg.getScreenCTM()?.inverse();
        const corners = [...svg.children]
            .filter((child) => !child.matches(chrome))
            .flatMap((child) => {
                const box = child.getBoundingClientRect();
                return box.width && box.height && matrix
                    ? [new DOMPoint(box.left, box.top), new DOMPoint(box.right, box.bottom)].map((point) =>
                          point.matrixTransform(matrix),
                      )
                    : [];
            });
        if (!corners.length) return svg.getAttribute("viewBox");
        const xs = corners.map((point) => point.x);
        const ys = corners.map((point) => point.y);
        const [x, y] = [Math.min(...xs) - pad, Math.min(...ys) - pad];
        const [w, h] = [Math.max(...xs) + pad - x, Math.max(...ys) + pad - y];
        const side = Math.max(w, h);
        return [x - (side - w) / 2, y - (side - h) / 2, side, side].map((n) => n.toFixed(1)).join(" ");
    };
    const thumbnail = (source, width, height, { side, type, quality }) => {
        const fit = Math.min(1, side / Math.max(width, height));
        const out = document.createElement("canvas");
        out.width = Math.round(width * fit);
        out.height = Math.round(height * fit);
        out.getContext("2d").drawImage(source, 0, 0, out.width, out.height);
        const image = out.toDataURL(type, quality);
        return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${out.width} ${out.height}"><image href="${image}" width="${out.width}" height="${out.height}"/></svg>`;
    };
    const preview = async (svg, canvas, scale, { look }) => {
        if (drawn(svg, canvas)) return thumbnail(canvas, canvas.width, canvas.height, look);
        const copy = svg.cloneNode(true);
        tint(svg, copy, look);
        copy.querySelectorAll(look.dropped).forEach((node) => node.remove());
        const mute = Boolean(copy.querySelector(look.marks));
        mute && copy.querySelectorAll(look.words).forEach((node) => node.remove());
        const style = document.createElementNS("http://www.w3.org/2000/svg", "style");
        style.textContent = used(svg) + look.css;
        copy.prepend(style);
        copy.setAttribute("xmlns", "http://www.w3.org/2000/svg");
        copy.setAttribute("viewBox", square(svg, mute ? { ...look, chrome: `${look.chrome},${look.words}` } : look));
        copy.setAttribute("width", String(look.side));
        copy.setAttribute("height", String(look.side));
        copy.setAttribute("preserveAspectRatio", "xMidYMid meet");
        const text = new XMLSerializer().serializeToString(copy);
        if (text.length <= look.budget) return text;
        const image = new Image();
        image.src = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(text)}`;
        await image.decode();
        return thumbnail(image, look.side * scale, look.side * scale, look);
    };
    const formats = { png: raster, svg: (svg) => vector(svg).text, pdf: page, frames, preview };
    addEventListener("message", async ({ data }) => {
        if (data?.sera !== "capture") return;
        fallback = data.background;
        try {
            const deep = data.format === "preview";
            const svg = largest("svg", deep);
            const canvas = largest("canvas", deep);
            if (data.format === "svg" && !svg) throw new Error("this chart is drawn on a canvas, export it as PNG");
            const result = await formats[data.format](svg, canvas, data.scale, data);
            parent.postMessage({ sera: "captured", data: result }, "*");
        } catch (error) {
            parent.postMessage({ sera: "captured", error: String(error?.message ?? error) }, "*");
        }
    });
    addEventListener("load", () => parent.postMessage({ sera: "ready" }, "*"));
}

const stage = () => getComputedStyle(document.querySelector(".chart-stage") ?? document.body).backgroundColor;

const UNTHROTTLED = { left: "0", zIndex: "-1", opacity: "0", pointerEvents: "none" };

const QUIET = "<style>*{animation:none!important;transition:none!important}</style>";

function page(html, scale, quiet) {
    const head = `<script>Object.defineProperty(window,"devicePixelRatio",{get:()=>${scale}});</script>${quiet ? QUIET : ""}<script>(${agent})()</script>`;
    return /<head[^>]*>/i.test(html) ? html.replace(/<head[^>]*>/i, (open) => open + head) : head + html;
}

export class Capture {
    constructor(
        html,
        {
            width,
            height,
            scale = 1,
            format = "png",
            background = stage(),
            motion = null,
            look = null,
            settle = SETTLE,
            live = motion !== null,
        },
    ) {
        this.motion = motion;
        this.look = look;
        this.settle = settle;
        this.live = live;
        this.html = html;
        this.background = background;
        this.width = width;
        this.height = height;
        this.scale = scale;
        this.format = format;
    }

    async blob() {
        const url = await this.run();
        const binary = atob(url.slice(url.indexOf(",") + 1));
        return new Blob([Uint8Array.from(binary, (c) => c.charCodeAt(0))], { type: "image/png" });
    }

    run() {
        const url = URL.createObjectURL(new Blob([page(this.html, this.scale, !this.motion)], { type: "text/html" }));
        const frame = document.createElement("iframe");
        frame.sandbox = "allow-scripts";
        Object.assign(frame.style, {
            position: "fixed",
            left: "-20000px",
            top: "0",
            width: `${this.width}px`,
            height: `${this.height}px`,
            border: "0",
            ...(this.live ? UNTHROTTLED : {}),
        });
        return new Promise((resolve, reject) => {
            const done = (finish) => {
                clearTimeout(timer);
                removeEventListener("message", listen);
                frame.remove();
                URL.revokeObjectURL(url);
                finish();
            };
            const timer = setTimeout(
                () => done(() => reject(new Error("the chart took too long to render"))),
                TIMEOUT + (this.motion ? (this.motion.count * 1000) / this.motion.fps : 0) * 3,
            );
            const listen = ({ source, data }) => {
                if (source !== frame.contentWindow) return;
                if (data?.sera === "ready") {
                    setTimeout(
                        () =>
                            frame.contentWindow?.postMessage(
                                {
                                    sera: "capture",
                                    format: this.format,
                                    scale: this.scale,
                                    background: this.background,
                                    motion: this.motion,
                                    look: this.look,
                                },
                                "*",
                            ),
                        this.motion ? 0 : this.settle,
                    );
                } else if (data?.sera === "captured") {
                    done(() => (data.error ? reject(new Error(data.error)) : resolve(data.data)));
                }
            };
            addEventListener("message", listen);
            frame.src = url;
            document.body.append(frame);
        });
    }
}
