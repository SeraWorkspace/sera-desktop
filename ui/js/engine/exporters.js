import { Registry } from "../core/registry.js";
import { Capture } from "./capture.js";
import { languages } from "./code.js";
import { draw, recipe } from "./families.js";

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
        return this.produce(await draw(size.width, size.height), size);
    }
}

export class CodeExporter extends Exporter {
    constructor(language) {
        super(language.id, `${language.title} code`, language.extension);
        this.language = language;
    }

    async payload(size) {
        return { text: this.language.source(await recipe(size.width, size.height)) };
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
languages.all().forEach((language) => exporters.register(new CodeExporter(language)));
