const tauri = () => window.__TAURI__;

export const desktop = () => Boolean(tauri()?.core);

export async function call(endpoint, args = {}) {
    return tauri().core.invoke("call", { endpoint, args });
}

export const dialog = () => tauri().dialog;

export const fullscreen = (on) => tauri()?.webviewWindow?.getCurrentWebviewWindow().setFullscreen?.(on);

export function listen(topic, handler) {
    return tauri().event.listen(topic, (event) => handler(event.payload));
}

export function onMenu(handler) {
    return tauri().event.listen("menu", (event) => handler(event.payload));
}

export function onDrop(handler) {
    return tauri().event.listen("tauri://drag-drop", (event) => handler(event.payload.paths ?? []));
}
