const HEADER = 16;
const NUMERIC = 1;
const TEXT = 2;

class Frame {
    constructor(buffer, rows, validity) {
        this.buffer = buffer;
        this.rows = rows;
        this.validity = validity;
    }

    valid(row) {
        return ((this.validity[row >>> 5] >>> (row & 31)) & 1) === 1;
    }
}

export class NumericFrame extends Frame {
    kind = "numeric";

    constructor(buffer, rows) {
        const words = Math.ceil(rows / 64) * 2;
        super(buffer, rows, new Uint32Array(buffer, HEADER + rows * 8, words));
        this.values = new Float64Array(buffer, HEADER, rows);
    }

    value(row) {
        return this.valid(row) ? this.values[row] : null;
    }
}

export class TextFrame extends Frame {
    kind = "text";

    constructor(buffer, rows, entries) {
        const codesEnd = HEADER + rows * 4;
        const validityStart = Math.ceil(codesEnd / 8) * 8;
        const words = Math.ceil(rows / 64) * 2;
        super(buffer, rows, new Uint32Array(buffer, validityStart, words));
        this.codes = new Uint32Array(buffer, HEADER, rows);
        this.dictionary = readEntries(buffer, validityStart + words * 4, entries);
    }

    value(row) {
        return this.valid(row) ? this.dictionary[this.codes[row]] : null;
    }
}

function readEntries(buffer, offset, entries) {
    const view = new DataView(buffer);
    const decoder = new TextDecoder();
    const values = new Array(entries);
    for (let i = 0; i < entries; i++) {
        const length = view.getUint32(offset, true);
        values[i] = decoder.decode(new Uint8Array(buffer, offset + 4, length));
        offset += 4 + length;
    }
    return values;
}

export function decode(buffer) {
    const view = new DataView(buffer);
    const rows = Number(view.getBigUint64(8, true));
    const frames = {
        [NUMERIC]: () => new NumericFrame(buffer, rows),
        [TEXT]: () => new TextFrame(buffer, rows, view.getUint32(4, true)),
    };
    const make = frames[view.getUint8(0)];
    if (!make) {
        throw new Error(`unknown column frame ${view.getUint8(0)}`);
    }
    return make();
}
