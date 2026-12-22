import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PORT = 9333
WIDTH = 1440
BOOK = os.path.join(ROOT, "crates", "core", "fixtures", "book.xlsx")
ORDERS = "CREATE TABLE orders(region TEXT, day TEXT, amount REAL, units INTEGER); CREATE TABLE customers(name TEXT, city TEXT); CREATE VIEW big AS SELECT * FROM orders WHERE amount > 50;"
QUERY = "SELECT region, ROUND(SUM(amount), 2) AS revenue FROM orders GROUP BY region"
REGION = {"action": "keep_where", "enabled": True, "column": "region", "operator": "ne", "value": "North", "targets": [], "rows": []}
TIDY = 'table.rename(#{ revenue: "Revenue", units: "Units" });\ntable.lower("channel");\ntable.add("price", |row| row.Revenue / row.Units);\n'
BIG = 'table.keep_where("Revenue", ">", 40000);\ntable.sort("Revenue", "desc");\ntable.save("big-months.csv");\n'
PIPELINE = {"steps": [{"name": "Tidy names", "code": TIDY, "enabled": True}, {"name": "Big months", "code": BIG, "enabled": True}]}
MARGIN = {"action": "hide_columns", "enabled": True, "column": "", "operator": "", "value": "", "targets": ["margin"], "rows": []}


def database(folder):
    path = os.path.join(folder, "shop.db")
    with sqlite3.connect(path) as connection:
        connection.executescript(ORDERS)
        connection.executemany(
            "INSERT INTO orders VALUES (?, ?, ?, ?)",
            [(("North", "South", "East")[i % 3], f"2024-0{1 + i % 9}-1{i % 9}", 5 + (i * 37) % 115, 1 + i % 9) for i in range(200)],
        )
    return path.replace("\\", "/")


def launch(exe, folder):
    env = dict(
        os.environ,
        USERNAME="Ada",
        SERA_DESKTOP_CONFIG=os.path.join(folder, "config"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={PORT}",
        WEBVIEW2_USER_DATA_FOLDER=os.path.join(folder, "webview"),
    )
    process = subprocess.Popen([exe], env=env)
    for _ in range(120):
        try:
            urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/version", timeout=1)
            return process
        except OSError:
            time.sleep(0.5)
    process.kill()
    raise SystemExit("the studio did not open its debugging port")


def shrink(path):
    image = Image.open(path).convert("RGB")
    if image.width > WIDTH:
        image = image.resize((WIDTH, round(image.height * WIDTH / image.width)), Image.LANCZOS)
    image.quantize(colors=256, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE).save(path, optimize=True)


class Studio:
    def __init__(self, page, out):
        self.page = page
        self.out = out

    def shot(self, name, wait=900):
        self.page.wait_for_timeout(wait)
        path = os.path.join(self.out, f"{name}.png")
        self.page.screenshot(path=path)
        shrink(path)
        print(name)

    def run(self, command):
        self.page.evaluate("(id) => import('./js/commands/registry.js').then(m => { m.commands.run(id); })", command)
        self.page.wait_for_timeout(500)

    def store(self, patch):
        self.page.evaluate("(patch) => import('./js/core/store.js').then(m => m.store.set(patch))", patch)

    def store_chart(self, patch):
        self.page.evaluate("(patch) => import('./js/core/store.js').then(m => m.store.setChart(patch))", patch)

    def open(self, path):
        self.page.evaluate("(p) => import('./js/commands/actions.js').then(m => { m.actions.openPath(p); })", path)
        self.page.wait_for_selector("#sections:not([hidden])")

    def close(self):
        self.page.keyboard.press("Escape")
        self.page.wait_for_timeout(400)


def chart_methods(studio, page):
    page.click("button.family:has(span:text-is('Bar'))")
    studio.store_chart(
        {
            "methods": [
                {"name": "subtitle", "enabled": True, "args": {"text": "Revenue by region"}},
                {"name": "hline", "enabled": True, "args": {"value": 900000, "label": "Target"}},
                {"name": "value_labels", "enabled": True, "args": {}},
            ]
        }
    )
    page.click(".section-title:text-is('Methods')")
    studio.shot("30-chart-methods", 2500)
    studio.store_chart({"methods": []})
    page.click("button.family:has(span:text-is('3D bar'))")


def explorer(studio, page):
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.fold('inspector'))")
    studio.run("data.explore")
    page.wait_for_selector("[data-panel=explorer] .explore-pairs li")
    studio.shot("31-explorer", 1500)
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('inspector'))")


def theme_studio(studio, page):
    page.click("button.family:has(span:text-is('Bar'))")
    studio.run("chart.theme-studio")
    for _ in range(3):
        page.click(".studio-palette button.tool")
    page.eval_on_selector_all(
        ".studio-palette input[type=color]",
        "(inputs) => ['#0f766e', '#f59e0b', '#be123c'].forEach((color, at) => { inputs[at].value = color; inputs[at].dispatchEvent(new Event('input', { bubbles: true })); })",
    )
    page.select_option("#theme-studio label:has-text('Font') select", "Georgia")
    page.select_option("#theme-studio label:has-text('Gridlines') select", "on")
    studio.shot("31-theme-studio", 2500)
    page.click("#theme-studio button:text-is('Cancel')")
    page.click("button.family:has(span:text-is('3D bar'))")


def dashboard(studio, page):
    for family in ["Bar", "Pie", "Line"]:
        page.click(f"button.family:has(span:text-is('{family}'))")
        page.wait_for_timeout(600)
        studio.run("chart.pin")
    studio.store({"mode": "board"})
    studio.shot("32-dashboard", 3500)
    page.click(".board-bar button:text-is('Highlight')")
    page.wait_for_timeout(1500)
    page.locator(".tile-frame").first.content_frame.locator("[data-lbl='East']").first.click()
    studio.shot("33-linked-selection", 3000)
    page.evaluate("() => import('./js/commands/link.js').then(m => m.link.use('off'))")
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('3D bar'))")


def appearance(studio, page):
    studio.store({"mode": "table"})
    studio.run("view.appearance")
    page.evaluate(
        "() => Promise.all([import('./js/commands/actions.js'), import('./js/engine/appearance.js')]).then(([a, ap]) => { const c = document.createElement('canvas'); c.width = 480; c.height = 320; const g = c.getContext('2d'); const fill = g.createLinearGradient(0, 0, 480, 320); fill.addColorStop(0, '#ff8a3d'); fill.addColorStop(1, '#6d28d9'); g.fillStyle = fill; g.fillRect(0, 0, 480, 320); const s = a.actions.appearance; const look = (id) => ap.looks.get(id); s.set(look('backdrop'), c.toDataURL()); s.set(look('backdropOpacity'), 40); s.set(look('headingsFont'), 'Georgia'); s.set(look('headingsSize'), 13); s.render(); })"
    )
    page.fill("#appearance input[aria-label='Theme name']", "Sunset")
    studio.shot("34-appearance", 1500)
    page.click("#appearance button:text-is('Cancel')")


def chart_tools(studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(800)
    studio.store_chart(
        {
            "bindings": {"labels": "region", "values": "revenue", "group": "channel"},
            "methods": [{"name": "callout", "args": {"index": 2, "text": "Online leads", "color": "#e11d48"}, "enabled": True}],
        }
    )
    page.click(".chart-tool.annotate")
    studio.shot("35-chart-tools", 2500)
    page.click(".chart-tool.annotate")
    studio.store_chart({"bindings": {"labels": "region", "values": "revenue", "group": ""}, "methods": []})


def chart_code(studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(800)
    studio.store_chart({"methods": [{"name": "value_labels", "enabled": True, "args": {}}]})
    page.wait_for_timeout(800)
    page.click(".chart-tool.code")
    page.wait_for_function("() => document.querySelector('#code .code-source')?.value.includes('sp.bar(')")
    studio.shot("36-chart-code", 1500)
    studio.close()
    studio.store_chart({"methods": []})


def tour(studio, page, db):
    studio.shot("01-welcome", 1500)
    page.click(".sample-list li:has-text('Retail') button")
    page.wait_for_timeout(2500)
    studio.store({"mode": "table"})
    studio.shot("02-grid-profiles", 1500)
    page.evaluate("(steps) => import('./js/commands/processes.js').then(m => m.processes.apply(steps))", [REGION, MARGIN])
    studio.shot("03-processes", 1500)
    explorer(studio, page)
    studio.store({"mode": "chart"})
    page.click("button.family:has-text('Bar') >> nth=0")
    studio.shot("04-chart-builder", 2500)
    page.click("button.family:has-text('3D bar')")
    studio.shot("05-chart-3d", 3500)
    chart_methods(studio, page)
    theme_studio(studio, page)
    dashboard(studio, page)
    studio.run("view.palette")
    page.keyboard.type("export")
    studio.shot("06-command-palette")
    studio.close()
    studio.run("file.export")
    studio.shot("07-export")
    studio.close()
    studio.run("view.tab-new")
    page.click("button.family:has-text('Pie')")
    studio.run("view.activity")
    studio.shot("08-tabs-activity", 1500)
    studio.open(BOOK.replace("\\", "/"))
    page.check("#sections input[value='Grid']")
    studio.shot("09-excel-sheets")
    studio.close()
    studio.open(db)
    page.fill("#sections textarea", QUERY)
    studio.shot("10-sqlite-query")
    studio.close()
    studio.run("file.open-url")
    page.fill("#url input", "https://raw.githubusercontent.com/mwaskom/seaborn-data/master/tips.csv")
    studio.shot("11-open-url")
    studio.close()
    studio.run("view.shortcuts")
    studio.shot("12-shortcuts")
    studio.close()
    studio.run("live.host")
    studio.shot("13-live-host")
    studio.close()
    page.evaluate(
        "() => import('./js/views/recovery.js').then(m => { new m.RecoveryDialog(document.getElementById('recovery')).ask({ datasets: 2, saved: Date.now() - 120000, project: 'C:/data/sales.sera' }); })"
    )
    studio.shot("14-recovery")
    studio.close()
    studio.run("view.theme")
    studio.store({"mode": "table"})
    studio.shot("15-dark-theme", 1500)
    studio.run("view.theme")
    page.evaluate("(p) => import('./js/commands/scripts.js').then(m => m.scripts.apply(p))", PIPELINE)
    studio.run("view.scripts")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => { m.scripts.edit(0); })")
    studio.shot("16-scripts", 1500)
    studio.close()
    appearance(studio, page)
    chart_tools(studio, page)
    chart_code(studio, page)


def main(exe, out):
    os.makedirs(out, exist_ok=True)
    folder = tempfile.mkdtemp(prefix="sera-screenshots-")
    process = launch(exe, folder)
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}")
            page = browser.contexts[0].pages[0]
            page.wait_for_timeout(3000)
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            tour(Studio(page, out), page, database(folder))
            browser.close()
            if errors:
                raise SystemExit("\n".join(errors))
    finally:
        process.kill()
        process.wait()
        shutil.rmtree(folder, ignore_errors=True)


if __name__ == "__main__":
    main(
        sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "target", "release", "sera-studio.exe"),
        sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "docs", "screenshots", "features"),
    )
