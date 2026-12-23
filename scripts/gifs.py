import base64
import io
import math
import os
import shutil
import sys
import tempfile

from PIL import Image, ImageChops
from playwright.sync_api import sync_playwright

import screenshots as shots

FPS = 12
WIDTH = 1200
HOLD = 1800
QUIET = 0.004
IDLE = 700
STAGE = ["#tabs", "#chart", "#dock-right"]
CURSOR = """
(() => {
  if (window.__reel) return;
  const style = document.createElement('style');
  style.textContent = `
    #reel-cursor { position: fixed; left: 0; top: 0; width: 22px; height: 22px; z-index: 2147483647; pointer-events: none;
      transition: transform 520ms cubic-bezier(.3,.7,.2,1); transform: translate(-40px, -40px); }
    .reel-ring { position: fixed; width: 34px; height: 34px; margin: -17px 0 0 -17px; border-radius: 50%; z-index: 2147483646;
      pointer-events: none; border: 2px solid #d4a24c; animation: reel-ring 520ms ease-out forwards; }
    @keyframes reel-ring { from { opacity: .95; transform: scale(.35); } to { opacity: 0; transform: scale(1.35); } }
  `;
  document.head.append(style);
  const cursor = document.createElement('div');
  cursor.id = 'reel-cursor';
  cursor.innerHTML = '<svg viewBox="0 0 22 22" width="22" height="22"><path d="M3 2 L3 18 L7.5 14 L10.5 20.5 L13.2 19.3 L10.3 13 L16.5 13 Z" fill="#111" stroke="#fff" stroke-width="1.6" stroke-linejoin="round"/></svg>';
  document.body.append(cursor);
  window.__reel = {
    move: (x, y) => { cursor.style.transform = `translate(${x - 3}px, ${y - 2}px)`; },
    ring: (x, y) => { const ring = document.createElement('div'); ring.className = 'reel-ring'; ring.style.left = `${x}px`; ring.style.top = `${y}px`; document.body.append(ring); setTimeout(() => ring.remove(), 600); },
  };
})()
"""


class Reel:
    def __init__(self, page, out):
        self.page = page
        self.out = out
        self.cdp = page.context.new_cdp_session(page)
        self.frames = []
        self.recording = False
        self.cdp.on("Page.screencastFrame", self.frame)

    def frame(self, event):
        if self.recording:
            self.frames.append((event["metadata"]["timestamp"], event["data"]))
        self.cdp.send("Page.screencastFrameAck", {"sessionId": event["sessionId"]})

    def cursor(self):
        self.page.evaluate(CURSOR)

    def start(self):
        self.cursor()
        self.frames = []
        self.recording = True
        self.cdp.send("Page.startScreencast", {"format": "png", "everyNthFrame": 1})
        self.page.wait_for_timeout(600)

    def stop(self, name, crop=None, width=WIDTH):
        self.page.wait_for_timeout(HOLD)
        box = self.box(crop)
        self.cdp.send("Page.stopScreencast")
        self.recording = False
        self.encode(os.path.join(self.out, f"{name}.gif"), box, width)
        print(name)

    def box(self, crop):
        if crop is None:
            return None
        rects = [self.page.locator(selector).first.bounding_box() for selector in ([crop] if isinstance(crop, str) else crop)]
        rects = [rect for rect in rects if rect]
        return (
            min(rect["x"] for rect in rects),
            min(rect["y"] for rect in rects),
            max(rect["x"] + rect["width"] for rect in rects),
            max(rect["y"] + rect["height"] for rect in rects),
        )

    def point(self, selector, click=True, nth=0):
        target = self.page.locator(selector).nth(nth)
        target.scroll_into_view_if_needed()
        rect = target.bounding_box()
        x, y = rect["x"] + rect["width"] / 2, rect["y"] + rect["height"] / 2
        self.page.evaluate("([x, y]) => window.__reel.move(x, y)", [x, y])
        self.page.mouse.move(x, y, steps=8)
        self.page.wait_for_timeout(560)
        if click:
            self.page.evaluate("([x, y]) => window.__reel.ring(x, y)", [x, y])
            self.page.mouse.click(x, y)
            self.page.wait_for_timeout(350)

    def write(self, text):
        for at in range(0, len(text), 3):
            self.page.keyboard.insert_text(text[at : at + 3])
            self.page.wait_for_timeout(30)

    def hide(self):
        self.page.evaluate("() => window.__reel.move(-40, -40)")

    def type(self, selector, text):
        self.point(selector)
        self.page.locator(selector).first.fill("")
        self.page.keyboard.type(text, delay=70)

    def grid(self):
        start, end = self.frames[0][0], self.frames[-1][0] + HOLD / 1000
        step = 1 / FPS
        times = [start + at * step for at in range(int((end - start) / step) + 1)]
        picked, cursor = [], 0
        for moment in times:
            while cursor + 1 < len(self.frames) and self.frames[cursor + 1][0] <= moment:
                cursor += 1
            picked.append(cursor)
        return picked

    def images(self, box, width):
        cache, size = {}, None
        viewport = self.page.viewport_size or self.page.evaluate("() => ({ width: innerWidth, height: innerHeight })")
        for index in self.grid():
            if index not in cache:
                image = Image.open(io.BytesIO(base64.b64decode(self.frames[index][1]))).convert("RGB")
                if box:
                    scale = image.width / viewport["width"]
                    image = image.crop(tuple(round(v * scale) for v in box))
                size = size or (min(image.width, width), round(image.height * min(image.width, width) / image.width))
                if image.size != size:
                    image = image.resize(size, Image.LANCZOS)
                cache[index] = image
            yield cache[index]

    def encode(self, path, box, width):
        frames, durations = [], []
        tick = round(1000 / FPS)
        idle = 0
        for image in self.images(box, width):
            if frames:
                change = ImageChops.difference(frames[-1], image).getbbox()
                area = 0 if change is None else (change[2] - change[0]) * (change[3] - change[1])
                if area < image.width * image.height * QUIET:
                    idle += tick
                    if change is None or idle > IDLE:
                        durations[-1] += 0 if idle > IDLE else tick
                        continue
                else:
                    idle = 0
            frames.append(image)
            durations.append(tick)
        durations[-1] += HOLD
        sample = Image.new("RGB", (frames[0].width, frames[0].height * min(len(frames), 6)))
        for at, index in enumerate(sorted({round(i * (len(frames) - 1) / 5) for i in range(6)})[:6]):
            sample.paste(frames[index], (0, at * frames[0].height))
        palette = sample.quantize(colors=255, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
        indexed = [frame.quantize(palette=palette, dither=Image.Dither.NONE) for frame in frames]
        indexed[0].save(path, save_all=True, append_images=indexed[1:], duration=durations, loop=0, optimize=False, disposal=1)


def charts(reel, studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(1500)
    reel.start()
    for family in ("Pie", "Line"):
        reel.point(f"button.family:has(span:text-is('{family}'))")
        page.wait_for_timeout(1300)
    reel.type(".catalog-search input", "treemap")
    page.wait_for_timeout(400)
    reel.point("button.family:visible >> nth=0")
    page.wait_for_timeout(1600)
    reel.stop("charts", STAGE)
    page.fill(".catalog-search input", "")


def explorer(reel, studio, page):
    studio.store({"mode": "table"})
    page.wait_for_timeout(800)
    header = ".grid-head .header:has-text('revenue')"
    reel.start()
    reel.point(header, click=False)
    page.click(header, button="right")
    page.wait_for_timeout(900)
    reel.point(".context-menu button:has-text('Find anomalies')")
    page.wait_for_selector("#column .kv")
    page.wait_for_timeout(2600)
    studio.close()
    reel.point(header, click=False)
    page.click(header, button="right")
    page.wait_for_timeout(700)
    reel.point(".context-menu button:has-text('Python code')")
    page.wait_for_selector("#column .column-code:not(:empty)")
    page.wait_for_timeout(2400)
    reel.stop("data-explorer", ["#tabs", "#table", "#dock-right"])
    studio.close()


def pipelines(reel, studio, page):
    page.evaluate("(steps) => import('./js/commands/processes.js').then(m => m.processes.apply(steps))", [shots.REGION, shots.MARGIN])
    studio.run("data.flow")
    page.wait_for_selector("#flow .flow-node")
    reel.start()
    reel.point("#flow button:has-text('Run fresh')")
    page.wait_for_selector("#flow .flow-chart iframe", state="attached", timeout=90000)
    page.wait_for_timeout(600)
    reel.point("#flow .flow-tabs button:has-text('Time')")
    reel.point("#flow .flow-node:has-text('Best months')")
    page.wait_for_timeout(1400)
    reel.point("#flow .flow-tabs button:has-text('Debugger')")
    page.wait_for_timeout(1400)
    reel.stop("pipelines", "#flow .dialog")
    studio.close()
    page.evaluate("() => import('./js/commands/processes.js').then(m => m.processes.apply([]))")


def dashboards(reel, studio, page):
    studio.store({"mode": "chart"})
    for family in ("Bar", "Treemap", "Line"):
        page.fill(".catalog-search input", family)
        page.click(f"button.family:has(span:text-is('{family}'))")
        page.wait_for_timeout(700)
        studio.run("chart.pin")
    page.fill(".catalog-search input", "")
    studio.store({"mode": "board"})
    page.wait_for_timeout(2500)
    reel.start()
    reel.point(".board-bar button:text-is('Highlight')")
    page.wait_for_timeout(1000)
    tap(page, 0, "East")
    page.wait_for_timeout(2200)
    reel.point(".board-bar button:text-is('Filter')")
    page.wait_for_timeout(2600)
    reel.stop("dashboards", ["#tabs", "#board"])
    page.evaluate("() => import('./js/commands/link.js').then(m => m.link.use('off'))")


def tap(page, tile, label):
    frame = page.locator(".tile-frame").nth(tile)
    target = frame.content_frame.locator(f"[data-lbl='{label}']").first
    inner = target.bounding_box()
    x, y = inner["x"] + inner["width"] / 2, inner["y"] + inner["height"] / 2
    page.evaluate("([x, y]) => window.__reel.move(x, y)", [x, y])
    page.wait_for_timeout(600)
    page.evaluate("([x, y]) => window.__reel.ring(x, y)", [x, y])
    target.click()


def presentation(reel, studio, page):
    studio.store({"mode": "chart"})
    for family in ("Bar", "Pie"):
        studio.run("view.tab-new")
        page.click(f"button.family:has(span:text-is('{family}'))")
        page.wait_for_timeout(900)
    studio.run("view.present")
    page.wait_for_selector("#present:not([hidden]) .present-frame")
    page.wait_for_timeout(2500)
    reel.start()
    reel.hide()
    page.wait_for_timeout(1200)
    for _ in range(3):
        page.keyboard.press("ArrowRight")
        page.wait_for_timeout(2800)
    reel.stop("presentation")
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)
    studio.store({"mode": "chart"})


def appearance(reel, studio, page):
    studio.store({"mode": "table"})
    studio.run("view.appearance")
    page.wait_for_timeout(600)
    reel.start()
    page.evaluate(
        "() => Promise.all([import('./js/commands/actions.js'), import('./js/engine/appearance.js')]).then(([a, ap]) => { window.__look = (id, value) => { const s = a.actions.appearance; s.set(ap.looks.get(id), value); s.render(); }; })"
    )
    canvas = "(() => { const c = document.createElement('canvas'); c.width = 480; c.height = 320; const g = c.getContext('2d'); const fill = g.createLinearGradient(0, 0, 480, 320); fill.addColorStop(0, '#ff8a3d'); fill.addColorStop(1, '#6d28d9'); g.fillStyle = fill; g.fillRect(0, 0, 480, 320); return c.toDataURL(); })()"
    reel.point("#appearance input[aria-label='Theme name']")
    page.keyboard.type("Sunset", delay=80)
    reel.point("#appearance button:has-text('Choose')", click=False)
    page.evaluate(f"() => window.__look('backdrop', {canvas})")
    page.wait_for_timeout(900)
    reel.point("#appearance label:has-text('Opacity')", click=False)
    for opacity in (10, 20, 30, 40):
        page.evaluate("(v) => window.__look('backdropOpacity', v)", opacity)
        page.wait_for_timeout(250)
    reel.point("#appearance select[aria-label='Headings font']", click=False)
    page.evaluate("() => window.__look('headingsFont', 'Georgia')")
    page.wait_for_timeout(900)
    reel.point("#appearance input[aria-label='Headings size (px)']", click=False)
    page.evaluate("() => window.__look('headingsSize', 13)")
    page.wait_for_timeout(1200)
    reel.stop("workspace")
    page.click("#appearance button:text-is('Cancel')")


def notebooks(reel, studio, page, folder):
    path = os.path.join(folder, "Projects", "sales-review.ipynb").replace("\\", "/")
    page.evaluate("(p) => import('./js/commands/notebooks.js').then(m => m.notebooks.open(p))", path)
    page.wait_for_selector(".notebook-cell")
    page.wait_for_timeout(1500)
    reel.start()
    reel.point("#notebook button:has-text('Run all')")
    page.wait_for_selector("text=Best region:", timeout=90000)
    page.wait_for_selector(".notebook-cell[data-index='3'] iframe")
    page.wait_for_timeout(500)
    page.evaluate("() => document.querySelector(\".notebook-cell[data-index='3'] iframe\").scrollIntoView({ block: 'end', behavior: 'smooth' })")
    page.wait_for_timeout(2200)
    page.wait_for_selector(".output-table", timeout=90000)
    page.evaluate("() => document.querySelector('.output-table').scrollIntoView({ block: 'center', behavior: 'smooth' })")
    page.wait_for_timeout(1600)
    reel.stop("notebooks", ["#tabs", "#notebook"])


def live_stream(reel, studio, page, folder):
    path = os.path.join(folder, "bench.csv")
    with open(path, "w", newline="\n") as handle:
        handle.write("t,value\n" + "".join(f"{t},{50 + 30 * math.sin(t / 8) + 8 * math.sin(t * 1.7):.2f}\n" for t in range(600)))
    studio.run("data.stream")
    page.select_option("#stream select.stream-feed", "replay")
    reel.start()
    page.fill("#stream input[aria-label='Address, port or path']", path.replace("\\", "/"))
    reel.point("#stream button:text-is('Start')")
    page.wait_for_selector("#stream", state="hidden")
    studio.store({"mode": "chart"})
    studio.run("view.tab-new")
    page.click("button.family:has(span:text-is('Line'))")
    studio.store_chart({"title": "Bench sensor, replayed"})
    page.wait_for_timeout(5000)
    reel.stop("live-streams")
    studio.run("data.stream-stop")
    page.click("button.entry:has(span.name:text-is('retail_sales.csv'))")
    page.wait_for_timeout(1000)


def chart3d(reel, studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(1200)
    reel.start()
    reel.point("button.family:has(span:text-is('3D bar'))")
    page.wait_for_timeout(2600)
    for move in ("orbit-left", "orbit-left", "zoom-in"):
        reel.point(f"button.camera-move.{move}")
        page.wait_for_timeout(500)
    reel.point("button.camera-move.spin")
    page.wait_for_timeout(3000)
    reel.point("button.camera-move.spin")
    page.wait_for_timeout(600)
    reel.stop("3d-charts", ["#tabs", "#chart"], 820)
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")


def grid(reel, studio, page):
    studio.store({"mode": "table"})
    page.wait_for_timeout(800)
    reel.start()
    reel.point(".grid-head .header:has-text('revenue')")
    page.wait_for_timeout(900)
    reel.point(".grid-head .header:has-text('revenue')")
    page.wait_for_timeout(900)
    body = page.locator("#table").first
    body.hover()
    for _ in range(5):
        page.mouse.wheel(0, 320)
        page.wait_for_timeout(260)
    page.wait_for_timeout(700)
    reel.point(".grid-head .header:has-text('channel')")
    page.wait_for_timeout(1600)
    reel.stop("grid-and-profiles", ["#tabs", "#table", "#dock-right"])
    page.locator("#table").first.hover()
    page.mouse.wheel(0, -5000)


def code(reel, studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(1200)
    reel.start()
    reel.point(".chart-tool.code")
    page.wait_for_function("() => document.querySelector('#code .code-source')?.value.includes('sp.bar(')")
    page.wait_for_timeout(2400)
    studio.close()
    reel.point("#toolbar button:has-text('Export')")
    page.wait_for_timeout(2600)
    reel.stop("export")
    studio.close()


def versions(reel, studio, page):
    studio.store({"mode": "table"})
    page.evaluate("() => import('./js/commands/versions.js').then(m => m.versions.save('raw'))")
    page.evaluate("(p) => import('./js/commands/scripts.js').then(m => m.scripts.apply(p))", {"steps": [{"name": "Reprice", "code": shots.REPRICE, "enabled": True}]})
    page.wait_for_timeout(1500)
    page.evaluate("() => import('./js/commands/versions.js').then(m => m.versions.save('repriced'))")
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('versions'))")
    page.wait_for_selector("[data-panel=versions] .version")
    page.wait_for_timeout(800)
    reel.start()
    reel.point("[data-panel=versions] .version:has-text('raw') button:has-text('Diff')")
    page.wait_for_selector("#diff .diff-table")
    page.wait_for_timeout(2200)
    reel.point("#diff .diff-key-field")
    page.wait_for_timeout(1400)
    reel.point("#diff .diff-key-field")
    reel.point("#diff .diff-tabs button[data-tab=spreads]")
    page.wait_for_selector("#diff .diff-spread iframe")
    page.wait_for_timeout(2600)
    reel.stop("versions-and-diff")
    studio.close()
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")


def runs(reel, studio, page):
    page.evaluate("(p) => import('./js/commands/scripts.js').then(m => m.scripts.apply(p))", {"steps": [{"name": "Reprice", "code": shots.REPRICE, "enabled": True}]})
    page.wait_for_timeout(1500)
    page.evaluate("() => import('./js/commands/runs.js').then(m => m.runs.take('repriced'))")
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.reveal('runs'); m.layout.fold('explorer'); m.layout.fold('inspector'); })")
    page.wait_for_selector("[data-panel=runs] .run")
    page.wait_for_timeout(800)
    reel.start()
    reel.point("[data-panel=runs] .run", click=False)
    reel.point("[data-panel=runs] .run button:has-text('Replay')")
    page.wait_for_selector("[data-panel=runs] .run-verdict strong")
    page.wait_for_timeout(1500)
    reel.point("[data-panel=runs] .run-environment summary")
    page.wait_for_timeout(2400)
    reel.stop("reproducibility", ["#tabs", "#table", "#dock-right"])
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.fold('runs'); m.layout.reveal('explorer'); m.layout.reveal('inspector'); })")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")


def logs(reel, studio, page):
    studio.run("view.logs")
    page.wait_for_selector("#logs .logs-table tbody tr")
    page.wait_for_timeout(800)
    reel.start()
    reel.point("#logs label:has-text('Group by run') input")
    page.wait_for_timeout(900)
    reel.point("#logs .logs-table tbody tr:not(.logs-group) >> nth=0")
    page.wait_for_timeout(1600)
    reel.point("#logs .logs-tabs button:has-text('Metrics')")
    page.wait_for_timeout(1200)
    reel.point("#logs .logs-lenses button:text-is('Slowest steps')")
    page.wait_for_selector("#logs .logs-chart iframe")
    page.wait_for_timeout(2600)
    reel.stop("run-logs")
    page.click("#logs button:text-is('Close')")


def scripts(reel, studio, page):
    studio.store({"mode": "table"})
    page.evaluate("() => import('./js/commands/processes.js').then(m => m.processes.apply([]))")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")
    page.wait_for_timeout(1200)
    reel.start()
    reel.point("button.link:has-text('New script')")
    page.wait_for_selector("textarea.script-code")
    reel.point("textarea.script-code")
    page.keyboard.press("Control+A")
    reel.write(shots.TIDY)
    page.wait_for_timeout(700)
    reel.point("button.tool.primary:has-text('Save and run')")
    page.wait_for_selector(".grid-head .header:has-text('price')")
    page.wait_for_timeout(2200)
    reel.stop("scripts")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")


def themes(reel, studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    studio.run("chart.theme-studio")
    page.wait_for_timeout(1200)
    reel.start()
    for _ in range(3):
        reel.point(".studio-palette button.tool")
        page.wait_for_timeout(300)
    page.eval_on_selector_all(
        ".studio-palette input[type=color]",
        "(inputs) => ['#0f766e', '#f59e0b', '#be123c'].forEach((color, at) => { inputs[at].value = color; inputs[at].dispatchEvent(new Event('input', { bubbles: true })); })",
    )
    page.wait_for_timeout(1400)
    reel.point("#theme-studio label:has-text('Font') select", click=False)
    page.select_option("#theme-studio label:has-text('Font') select", "Georgia")
    page.wait_for_timeout(1400)
    reel.point("#theme-studio label:has-text('Gridlines') select", click=False)
    page.select_option("#theme-studio label:has-text('Gridlines') select", "on")
    page.wait_for_timeout(2200)
    reel.stop("themes-and-brand-kits")
    page.click("#theme-studio button:text-is('Cancel')")


def python(reel, studio, page):
    studio.run("data.python")
    page.wait_for_timeout(800)
    page.fill("#python textarea", shots.PY.replace('row["Revenue"]', 'row["revenue"]'))
    page.wait_for_timeout(600)
    reel.start()
    reel.point("#python button.primary")
    page.wait_for_selector("#python .python-charts iframe", timeout=60000)
    page.wait_for_timeout(2800)
    reel.stop("python")
    page.click("#python button:text-is('Close')")


def sources(reel, studio, page, folder):
    db = shots.database(folder)
    reel.start()
    studio.open(shots.BOOK.replace("\\", "/"))
    page.wait_for_timeout(1200)
    reel.point("#sections input[value='Grid']")
    page.wait_for_timeout(1600)
    studio.close()
    studio.open(db)
    page.wait_for_timeout(800)
    reel.point("#sections textarea")
    page.locator("#sections textarea").focus()
    reel.write(shots.QUERY)
    page.wait_for_timeout(1800)
    reel.stop("opening-data")
    studio.close()


STORIES = {
    "charts": lambda reel, studio, page, folder: charts(reel, studio, page),
    "data-explorer": lambda reel, studio, page, folder: explorer(reel, studio, page),
    "pipelines": lambda reel, studio, page, folder: pipelines(reel, studio, page),
    "dashboards": lambda reel, studio, page, folder: dashboards(reel, studio, page),
    "presentation": lambda reel, studio, page, folder: presentation(reel, studio, page),
    "workspace": lambda reel, studio, page, folder: appearance(reel, studio, page),
    "notebooks": notebooks,
    "live-streams": live_stream,
    "3d-charts": lambda reel, studio, page, folder: chart3d(reel, studio, page),
    "grid-and-profiles": lambda reel, studio, page, folder: grid(reel, studio, page),
    "export": lambda reel, studio, page, folder: code(reel, studio, page),
    "versions-and-diff": lambda reel, studio, page, folder: versions(reel, studio, page),
    "reproducibility": lambda reel, studio, page, folder: runs(reel, studio, page),
    "run-logs": lambda reel, studio, page, folder: logs(reel, studio, page),
    "scripts": lambda reel, studio, page, folder: scripts(reel, studio, page),
    "themes-and-brand-kits": lambda reel, studio, page, folder: themes(reel, studio, page),
    "python": lambda reel, studio, page, folder: python(reel, studio, page),
    "opening-data": sources,
}


def main(exe, out, only):
    os.makedirs(out, exist_ok=True)
    folder = tempfile.mkdtemp(prefix="sera-gifs-", dir=os.environ.get("SERA_SCREENSHOTS_ROOT"))
    python = shots.workspace(folder)
    process = shots.launch(exe, folder, python)
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{shots.PORT}")
            page = browser.contexts[0].pages[0]
            page.wait_for_timeout(3000)
            studio = shots.Studio(page, out)
            reel = Reel(page, out)
            page.click(".sample-list li:has-text('Retail') button")
            page.wait_for_timeout(2500)
            for name, story in STORIES.items():
                if not only or name in only:
                    story(reel, studio, page, folder)
            browser.close()
    finally:
        process.kill()
        process.wait()
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main(
        sys.argv[1] if len(sys.argv) > 1 else os.path.join(shots.ROOT, "target", "release", "sera-studio.exe"),
        sys.argv[2] if len(sys.argv) > 2 else os.path.join(shots.ROOT, "docs", "gifs"),
        sys.argv[3:],
    )
