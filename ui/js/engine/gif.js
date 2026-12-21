const COLORS = 256;

class Bytes {
    #parts = [];

    byte(...values) {
        this.#parts.push(...values);
    }

    word(value) {
        this.byte(value & 255, (value >> 8) & 255);
    }

    text(value) {
        this.byte(...[...value].map((c) => c.charCodeAt(0)));
    }

    blob() {
        return new Blob([Uint8Array.from(this.#parts)], { type: "image/gif" });
    }
}

class Palette {
    constructor(frames) {
        const counts = new Map();
        frames.forEach(({ data }) => {
            for (let i = 0; i < data.length; i += 16) {
                const key = Palette.key(data[i], data[i + 1], data[i + 2]);
                counts.set(key, (counts.get(key) ?? 0) + 1);
            }
        });
        this.colors = [...counts.entries()]
            .sort((a, b) => b[1] - a[1])
            .slice(0, COLORS)
            .map(([key]) => [((key >> 10) & 31) << 3, ((key >> 5) & 31) << 3, (key & 31) << 3]);
        while (this.colors.length < COLORS) this.colors.push([0, 0, 0]);
        this.cache = new Map();
    }

    static key(r, g, b) {
        return ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
    }

    index(r, g, b) {
        const key = Palette.key(r, g, b);
        if (!this.cache.has(key)) {
            let best = 0;
            let distance = Infinity;
            this.colors.forEach(([cr, cg, cb], at) => {
                const d = (cr - r) ** 2 + (cg - g) ** 2 + (cb - b) ** 2;
                if (d < distance) [best, distance] = [at, d];
            });
            this.cache.set(key, best);
        }
        return this.cache.get(key);
    }
}

function compress(indices, out) {
    const size = 8;
    const clear = 1 << size;
    const end = clear + 1;
    let width = size + 1;
    let next = end + 1;
    let table = new Map();
    let buffer = 0;
    let bits = 0;
    const block = [];
    const emit = (code) => {
        buffer |= code << bits;
        bits += width;
        while (bits >= 8) {
            block.push(buffer & 255);
            buffer >>= 8;
            bits -= 8;
        }
    };
    emit(clear);
    let prefix = indices[0];
    for (let i = 1; i < indices.length; i++) {
        const k = indices[i];
        const key = prefix * 4096 + k;
        if (table.has(key)) {
            prefix = table.get(key);
            continue;
        }
        emit(prefix);
        if (next < 4096) {
            table.set(key, next++);
            if (next > 1 << width && width < 12) width++;
        } else {
            emit(clear);
            table = new Map();
            width = size + 1;
            next = end + 1;
        }
        prefix = k;
    }
    emit(prefix);
    emit(end);
    bits > 0 && block.push(buffer & 255);
    out.byte(size);
    for (let at = 0; at < block.length; at += 255) {
        const chunk = block.slice(at, at + 255);
        out.byte(chunk.length, ...chunk);
    }
    out.byte(0);
}

export function encodeGif(frames, { width, height, delay }) {
    const palette = new Palette(frames);
    const out = new Bytes();
    out.text("GIF89a");
    out.word(width);
    out.word(height);
    out.byte(0xf7, 0, 0);
    palette.colors.forEach((color) => out.byte(...color));
    out.byte(0x21, 0xff, 11);
    out.text("NETSCAPE2.0");
    out.byte(3, 1, 0, 0, 0);
    frames.forEach(({ data }) => {
        out.byte(0x21, 0xf9, 4, 0);
        out.word(Math.round(delay / 10));
        out.byte(0, 0);
        out.byte(0x2c);
        out.word(0);
        out.word(0);
        out.word(width);
        out.word(height);
        out.byte(0);
        const indices = new Uint8Array(width * height);
        for (let p = 0, i = 0; p < indices.length; p++, i += 4)
            indices[p] = palette.index(data[i], data[i + 1], data[i + 2]);
        compress(indices, out);
    });
    out.byte(0x3b);
    return out.blob();
}
