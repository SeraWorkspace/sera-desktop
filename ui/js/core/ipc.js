import { decode } from "./wire.js";

const tauri = () => window.__TAURI__;

export const desktop = () => Boolean(tauri()?.core);

export async function call(endpoint, args = {}) {
    return tauri().core.invoke("call", { endpoint, args });
}

const columns = new Map();

export async function column(dataset, name) {
    const key = `${dataset}\u0000${name}`;
    if (!columns.has(key)) {
        columns.set(
            key,
            tauri()
                .core.invoke("column", { dataset, name })
                .then((bytes) => decode(bytes instanceof ArrayBuffer ? bytes : new Uint8Array(bytes).buffer)),
        );
    }
    return columns.get(key);
}

export function forget(dataset) {
    [...columns.keys()].filter((k) => k.startsWith(`${dataset}\u0000`)).forEach((k) => columns.delete(k));
}

export const dialog = () => tauri().dialog;

export function onDrop(handler) {
    return tauri().event.listen("tauri://drag-drop", (event) => handler(event.payload.paths ?? []));
}
