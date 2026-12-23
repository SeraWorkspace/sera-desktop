import { Registry } from "../core/registry.js";
import { Capture } from "./capture.js";
import { languages } from "./code.js";
import { draw, recipe } from "./families.js";
import { encodeGif } from "./gif.js";

const EXPORTING = { exporting: true };

export class Exporter {
    constructor(id, title, extension) {
        this.id = id;
        this.title = title;
        this.extension = extension;
    }

    get raster() {
        return false;
    }

    get endpoint() {
        return "export.text";
    }

    async produce() {
        return {};
    }

    async payload(size) {
        return this.produce(await draw(size.width, size.height, undefined, undefined, EXPORTING), size);
    }
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

const base64 = (blob) =>
    new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result).slice(String(reader.result).indexOf(",") + 1));
        reader.onerror = () => reject(reader.error);
        reader.readAsDataURL(blob);
    });

export class MotionExporter extends Exporter {
    constructor(id, title, extension, { seconds, fps }) {
        super(id, title, extension);
        this.seconds = seconds;
        this.fps = fps;
    }

    get endpoint() {
        return "export.bytes";
    }

    frames(html, size) {
        const motion = { count: Math.round(this.seconds * this.fps), fps: this.fps, spin: true };
        return new Capture(html, { ...size, scale: 1, format: "frames", motion }).run();
    }

    async encode() {
        return new Blob();
    }

    async produce(html, size) {
        return { base64: await base64(await this.encode(await this.frames(html, size))) };
    }
}

export class GifExporter extends MotionExporter {
    async encode(frames) {
        const [{ width, height }] = frames;
        return encodeGif(frames, { width, height, delay: 1000 / this.fps });
    }
}

export class VideoExporter extends MotionExporter {
    constructor(id, title, extension, timing, types) {
        super(id, title, extension, timing);
        this.types = types;
    }

    async encode(frames) {
        const type = this.types.find((candidate) => MediaRecorder.isTypeSupported(candidate));
        if (!type) throw new Error(`this system cannot record ${this.title}`);
        const [{ width, height }] = frames;
        const canvas = Object.assign(document.createElement("canvas"), { width, height });
        const context = canvas.getContext("2d");
        const stream = canvas.captureStream(0);
        const [track] = stream.getVideoTracks();
        const recorder = new MediaRecorder(stream, { mimeType: type, videoBitsPerSecond: 8000000 });
        const chunks = [];
        recorder.ondataavailable = (event) => event.data.size && chunks.push(event.data);
        const stopped = new Promise((resolve) => (recorder.onstop = resolve));
        recorder.start();
        for (const frame of frames) {
            context.putImageData(frame, 0, 0);
            track.requestFrame();
            await wait(1000 / this.fps);
        }
        recorder.stop();
        await stopped;
        return new Blob(chunks, { type });
    }
}

export class CodeExporter extends Exporter {
    constructor(language) {
        super(language.id, `${language.title} code`, language.extension);
        this.language = language;
    }

    async payload(size) {
        return { text: this.language.source(await recipe(size.width, size.height, undefined, undefined, EXPORTING)) };
    }
}

export class HtmlExporter extends Exporter {
    async produce(html) {
        return { text: html };
    }
}

export class SvgExporter extends Exporter {
    async produce(html, size) {
        return { text: await new Capture(html, { ...size, scale: 1, format: "svg" }).run() };
    }
}

export class PngExporter extends Exporter {
    get raster() {
        return true;
    }

    get endpoint() {
        return "export.bytes";
    }

    async produce(html, size) {
        const url = await new Capture(html, { ...size, format: "png" }).run();
        return { base64: url.slice(url.indexOf(",") + 1) };
    }
}

export class PdfExporter extends Exporter {
    get endpoint() {
        return "export.pdf";
    }

    async produce(html, size) {
        return { svg: await new Capture(html, { ...size, scale: 2, format: "pdf" }).run() };
    }
}

export const exporters = new Registry();

exporters.register(new PngExporter("png", "PNG image", "png"));
exporters.register(new SvgExporter("svg", "SVG vector", "svg"));
exporters.register(new PdfExporter("pdf", "PDF document", "pdf"));
exporters.register(new HtmlExporter("html", "Interactive HTML", "html"));
exporters.register(new GifExporter("gif", "Animated GIF", "gif", { seconds: 4, fps: 12 }));
exporters.register(
    new VideoExporter("mp4", "MP4 video", "mp4", { seconds: 6, fps: 30 }, [
        "video/mp4;codecs=avc1.42E01E",
        "video/mp4;codecs=avc1",
        "video/mp4",
    ]),
);
languages.all().forEach((language) => exporters.register(new CodeExporter(language)));
