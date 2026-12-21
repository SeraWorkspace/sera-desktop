const FRAME = "chart:frame";
const SIZE = "chart:size";
const SETTLE = 160;
const FRAME_STYLE =
    "<style>html,body{margin:0;padding:0!important;height:100%;overflow:hidden;background:transparent}</style>";

const tauri = window.__TAURI__;
const current = tauri.webviewWindow.getCurrentWebviewWindow();
const frame = document.querySelector(".chart-frame");
const overlay = document.querySelector(".chart-overlay");

let url = null;
let timer = 0;

function show({ title, html, message, theme }) {
    document.documentElement.dataset.theme = theme;
    document.title = `${title} · Sera Desktop`;
    overlay.textContent = message ?? "";
    overlay.className = `chart-overlay ${message ? "error" : "ready"}`;
    if (!html) return;
    const page = /<\/head>/i.test(html) ? html.replace(/<\/head>/i, `${FRAME_STYLE}</head>`) : FRAME_STYLE + html;
    const previous = url;
    url = URL.createObjectURL(new Blob([page], { type: "text/html" }));
    frame.src = url;
    previous && setTimeout(() => URL.revokeObjectURL(previous), 2000);
}

function measure() {
    clearTimeout(timer);
    timer = setTimeout(
        () => tauri.event.emitTo("main", SIZE, { label: current.label, width: innerWidth, height: innerHeight }),
        SETTLE,
    );
}

current.listen(FRAME, ({ payload }) => show(payload)).then(measure);
window.addEventListener("resize", measure);
