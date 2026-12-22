const answers = { open: [], save: [] };
const events = new Map();

async function invoke(command, { endpoint, args }) {
    const response = await fetch("/call", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ endpoint, args }),
    });
    const body = await response.json();
    if (!response.ok) throw body.error;
    return body.value;
}

async function listen(topic, handler) {
    events.set(topic, [...(events.get(topic) ?? []), handler]);
    return () =>
        events.set(
            topic,
            (events.get(topic) ?? []).filter((h) => h !== handler),
        );
}

const current = { label: "main", listen, setFocus: async () => {}, setFullscreen: async () => {} };

class WebviewWindow {
    constructor(label) {
        this.label = label;
    }

    once() {
        return Promise.resolve(() => {});
    }
}

window.__TAURI__ = {
    core: { invoke },
    event: { listen, emitTo: async () => {} },
    dialog: {
        open: async () => answers.open.shift() ?? null,
        save: async () => answers.save.shift() ?? null,
        message: async () => {},
    },
    webviewWindow: { getCurrentWebviewWindow: () => current, WebviewWindow },
    window: { Window: { getByLabel: async () => current } },
};

window.harness = {
    answers,
    emit: (topic, payload) => (events.get(topic) ?? []).forEach((handler) => handler({ payload })),
};
