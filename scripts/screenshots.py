import os
import shutil
import sqlite3
import hashlib
import io
import json
import math
import subprocess
import sys
import sysconfig
import tempfile
import time
import urllib.request

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PORT = int(os.environ.get("SERA_SCREENSHOTS_PORT", "9333"))
WIDTH = 1440
BOOK = os.path.join(ROOT, "crates", "core", "fixtures", "book.xlsx")
ORDERS = "CREATE TABLE orders(region TEXT, day TEXT, amount REAL, units INTEGER); CREATE TABLE customers(name TEXT, city TEXT); CREATE VIEW big AS SELECT * FROM orders WHERE amount > 50;"
QUERY = "SELECT region, ROUND(SUM(amount), 2) AS revenue FROM orders GROUP BY region"
REGION = {"action": "keep_where", "enabled": True, "column": "region", "operator": "ne", "value": "North", "targets": [], "rows": []}
TIDY = 'table.rename(#{ revenue: "Revenue", units: "Units" });\ntable.lower("channel");\ntable.add("price", |row| row.Revenue / row.Units);\n'
BIG = 'table.keep_where("Revenue", ">", 40000);\ntable.sort("Revenue", "desc");\ntable.save("big-months.csv");\n'
REPRICE = 'table.map("revenue", |v| v * 1.08);\ntable.drop_where("region", "=", "West");\ntable.add("price", |row| row.revenue / row.units);\n'
PIPELINE = {"steps": [{"name": "Tidy names", "code": TIDY, "enabled": True}, {"name": "Big months", "code": BIG, "enabled": True}]}
MARGIN = {"action": "hide_columns", "enabled": True, "column": "", "operator": "", "value": "", "targets": ["margin"], "rows": []}
PLUGIN = os.path.join(ROOT, "docs", "plugins", "pipe-tables")
CATALOG = "https://raw.githubusercontent.com/SeraWorkspace/sera-desktop-plugins/main/index.json"
BROKEN = {"name": "Unit converter", "version": "0.2.0", "description": "Converts miles to kilometres.", "transforms": [{"function": "km", "title": "table.km(\"column\")"}]}
RATES = {
    "id": "currency-rates",
    "name": "Currency rates",
    "version": "0.4.1",
    "api": "^2",
    "description": "Converts amounts with the day's exchange rates.",
    "author": "Grace Hopper",
    "license": "Apache-2.0",
    "capabilities": ["network", "files"],
    "settings": [
        {"key": "base", "title": "Base currency", "type": "enum", "options": ["EUR", "USD", "GBP"]},
        {"key": "decimals", "title": "Decimals", "type": "number", "default": 2, "min": 0, "max": 6},
        {"key": "cache", "title": "Keep a local copy", "type": "bool", "default": True},
    ],
    "transforms": [{"function": "convert", "title": "table.convert(\"column\", \"USD\")"}],
}
SALES = "region,month,revenue,units\n" + "".join(
    f"{region},{month},{revenue},{units}\n"
    for month, scale in (("jan", 1.0), ("feb", 1.1), ("mar", 1.25))
    for region, revenue, units in (("North", 1200, 40), ("South", 860, 31), ("East", 1430, 52), ("West", 990, 35))
    for revenue, units in ((round(revenue * scale), round(units * scale)),)
)
BEST = 'best = sales[sales["revenue"] > 1000].sort_values("revenue", ascending=False)\nbest.groupby("region")["revenue"].sum()'
CELLS = [
    ("markdown", "# Quarterly sales review\n\nRevenue by region for the first quarter, read from `sales.csv` and charted with **SeraPlot**."),
    ("code", 'import csv\n\nwith open("sales.csv") as handle:\n    rows = list(csv.DictReader(handle))\nprint(len(rows), "rows,", len({row["region"] for row in rows}), "regions")'),
    ("code", 'totals = {}\nfor row in rows:\n    totals[row["region"]] = totals.get(row["region"], 0) + int(row["revenue"])\ntotals'),
    ("code", 'import seraplot as sp\n\nsp.bar("Revenue by region", labels=list(totals), values=list(totals.values()))'),
    ("code", 'best = max(totals, key=totals.get)\nprint(f"Best region: {best} with {totals[best]:,} in revenue")'),
    ("code", 'import pandas as pd\n\nframe = pd.read_csv("sales.csv")\nframe.groupby(["region", "month"], as_index=False)[["revenue", "units"]].sum()'),
]
SCORING = [
    ("code", "import numpy as np\nimport pandas as pd"),
    ("code", "orders = pd.DataFrame({\n    \"amount\": np.random.default_rng(7).gamma(2.0, 40.0, 400_000),\n    \"units\": np.random.default_rng(8).integers(1, 9, 400_000),\n})"),
    ("code", "class Scored:\n    def __init__(self, value):\n        self.value = value\n\nseen = []"),
    ("code", "def score(frame):\n    seen.append(frame[\"amount\"].to_numpy().copy())\n    seen.extend(Scored(at) for at in range(2000))\n    return len(seen)\n\nscore(orders)"),
    ("code", "summary = orders.describe()\nsummary"),
]
NOTES = "## What's new\n\n- **Memory profiler** for notebooks: memory by run, by variable and by type, with leak warnings.\n- **Run history**: compare two runs of a notebook and go back to an earlier one.\n- Reports: export a notebook as a web page with live charts, or as a PDF.\n\n## Fixes\n\n- Charts keep their colours when a notebook is shared in a live session.\n- Opening a 2 GB CSV no longer freezes the progress bar.\n"
RELEASE = {
    "tag_name": "v0.2.0",
    "draft": False,
    "prerelease": True,
    "name": "Sera Desktop 0.2.0",
    "body": NOTES,
    "html_url": "https://github.com/SeraWorkspace/sera-desktop/releases/tag/v0.2.0",
    "published_at": "2026-12-22T09:00:00Z",
}
TARGET = 'totals = {}\nfor row in rows:\n    if row["month"] != "jan":\n        totals[row["region"]] = totals.get(row["region"], 0) + int(row["revenue"])\ntotals'
PY = 'import seraplot as sp\n\ntotals = {}\nfor row in rows:\n    totals[row["region"]] = totals.get(row["region"], 0) + row["Revenue"]\n\nprint(len(rows), "rows, best region:", max(totals, key=totals.get))\nshow(sp.bar("Revenue by region", labels=list(totals), values=list(totals.values())))\n'
CRASH = {
    "kind": "panic",
    "version": "0.1.0",
    "os": "windows",
    "arch": "x86_64",
    "message": "index out of bounds: the len is 3 but the index is 7",
    "location": "crates/core/src/table/column.rs:214:9",
    "trace": "   0: sera_desktop_core::table::column::Column::value\n   1: sera_desktop_core::chart::shape::group\n   2: sera_desktop_studio::shapes::shape\n   3: sera_desktop_studio::ipc::dispatch",
}
LOGO = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 40"><rect width="40" height="40" rx="10" fill="#0f766e"/><path d="M8 26c6-10 12-10 18 0s10 6 6-6" stroke="#fff" stroke-width="4" fill="none" stroke-linecap="round"/><text x="48" y="27" font-family="Georgia" font-size="18" fill="#0f766e">Harbor</text></svg>'


def database(folder):
    path = os.path.join(folder, "shop.db")
    with sqlite3.connect(path) as connection:
        connection.executescript(ORDERS)
        connection.executemany(
            "INSERT INTO orders VALUES (?, ?, ?, ?)",
            [(("North", "South", "East")[i % 3], f"2024-0{1 + i % 9}-1{i % 9}", 5 + (i * 37) % 115, 1 + i % 9) for i in range(200)],
        )
    return path.replace("\\", "/")


def workspace(folder):
    project = os.path.join(folder, "Projects")
    os.makedirs(project)
    os.makedirs(os.path.join(folder, "Temp"))
    with open(os.path.join(project, "sales.csv"), "w", newline="\n") as handle:
        handle.write(SALES)
    for name, source in (("sales-review", CELLS), ("scoring", SCORING)):
        cells = [
            {"cell_type": kind, "metadata": {}, "source": text.splitlines(True)}
            | ({"execution_count": None, "outputs": []} if kind == "code" else {})
            for kind, text in source
        ]
        notebook = {"cells": cells, "metadata": {"kernelspec": {"display_name": "Python 3", "language": "python", "name": "python3"}}, "nbformat": 4, "nbformat_minor": 5}
        with open(os.path.join(project, f"{name}.ipynb"), "w") as handle:
            json.dump(notebook, handle, indent=1)
    with open(os.path.join(folder, "harbor.svg"), "w") as handle:
        handle.write(LOGO)
    plugins = os.path.join(folder, "config", "plugins")
    os.makedirs(plugins)
    with open(os.path.join(folder, "config", "settings.json"), "w") as handle:
        json.dump({"updates.checked": int(time.time() * 1000), "updates.prerelease": True}, handle)
    shutil.copytree(PLUGIN, os.path.join(plugins, "pipe-tables"))
    os.makedirs(os.path.join(plugins, "currency-rates"))
    with open(os.path.join(plugins, "currency-rates", "plugin.json"), "w") as handle:
        json.dump(RATES, handle, indent=2)
    with open(os.path.join(plugins, "currency-rates", "main.rhai"), "w") as handle:
        handle.write('fn convert(name, to) { this.map(name, |v| v * 1.0); }\n')
    os.makedirs(os.path.join(plugins, "unit-converter"))
    with open(os.path.join(plugins, "unit-converter", "plugin.json"), "w") as handle:
        json.dump(BROKEN, handle)
    with open(os.path.join(plugins, "unit-converter", "main.rhai"), "w") as handle:
        handle.write("fn km(name) {\n    this.map(name, |v| v * 1.609\n}\n")
    subprocess.run([sys.executable, "-m", "venv", os.path.join(project, ".venv")], check=True)
    subprocess.run([sys.executable, "-m", "venv", "--without-pip", os.path.join(folder, ".venv")], check=True)
    with open(os.path.join(project, ".venv", "Lib", "site-packages", "host.pth"), "w") as handle:
        handle.write(sysconfig.get_paths()["purelib"])
    pythons = ("python.exe", "python3.exe", "python", "python3")
    folders = [p for p in os.environ.get("PATH", "").split(os.pathsep) if p and not any(os.path.isfile(os.path.join(p, n)) for n in pythons)]
    return {
        "APPDATA": os.path.join(folder, "AppData"),
        "PROGRAMDATA": os.path.join(folder, "ProgramData"),
        "TEMP": os.path.join(folder, "Temp"),
        "TMP": os.path.join(folder, "Temp"),
        "PATH": os.pathsep.join([os.path.join(project, ".venv", "Scripts"), *folders]),
    }


def launch(exe, folder, python):
    hidden = ("VIRTUAL_ENV", "CONDA_PREFIX", "PYTHONHOME", "PYTHONPATH")
    env = dict(
        {key: value for key, value in os.environ.items() if key not in hidden},
        **python,
        USERNAME="Ada",
        SERA_DESKTOP_CONFIG=os.path.join(folder, "config"),
        SERA_DESKTOP_RELEASES=os.path.join(folder, "releases.json"),
        WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=f"--remote-debugging-port={PORT} --lang=en-US",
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
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.fold('explorer'))")
    page.click("button.family:has(span:text-is('Bar'))")
    studio.store_chart(
        {
            "methods": [
                {"name": "subtitle", "enabled": True, "args": {"text": "Revenue by region"}},
                {"name": "hline", "enabled": True, "args": {"value": 900000, "color": "#ef4444", "label": "Target"}},
            ]
        }
    )
    page.wait_for_selector(".method-filter small:not(:has-text('measuring'))", timeout=60000)
    page.fill(".method-search input", "label")
    page.evaluate("() => document.querySelector('.method-title').scrollIntoView({ block: 'start' })")
    studio.shot("30-chart-methods", 2500)
    page.fill(".method-search input", "")
    studio.store_chart({"methods": []})
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('explorer'))")
    page.click("button.family:has(span:text-is('3D bar'))")


def chart_library(studio, page):
    studio.run("chart.library")
    page.wait_for_selector("#library:not([hidden]) .library:not(.busy) .library-install", timeout=60000)
    studio.shot("44-seraplot-library", 1500)
    studio.close()


def chart_catalog(studio, page):
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.fold('explorer'))")
    page.click(".catalog-kind:text-is('Map')")
    page.fill(".catalog-search input", "bivariate")
    page.click("button.family:visible >> nth=0")
    page.wait_for_selector("[data-param=secondary_values]")
    page.wait_for_timeout(1500)
    page.evaluate("() => document.querySelector('.catalog-search').scrollIntoView({ block: 'start' })")
    studio.shot("36-chart-catalog", 3000)
    page.fill(".catalog-search input", "")
    page.click(".catalog-kind:text-is('All')")
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('explorer'))")
    page.click("button.family:has(span:text-is('3D bar'))")


def explorer(studio, page):
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.fold('inspector'))")
    studio.run("data.explore")
    page.wait_for_selector("[data-panel=explorer] .explore-pairs li")
    studio.shot("31-explorer", 1500)
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('inspector'))")


def script_cache(studio, page):
    studio.run("data.scripts-run")
    page.wait_for_selector("[data-panel=scripts] .script-cached")
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.resize('left', 400); m.layout.reveal('cache'); ['datasets', 'processes'].forEach((id) => m.layout.fold(id)); })")
    studio.shot("36-scripts-cache", 1200)
    page.evaluate("() => import('./js/layout/layout.js').then(m => { ['datasets', 'processes', 'cache'].forEach((id) => m.layout.fold(id)); m.layout.resize('left', 248); })")


def column_menu(studio, page):
    header = ".grid-head .header:has-text('revenue')"
    page.click(header, button="right")
    studio.shot("32-column-menu")
    page.click(".context-menu button:has-text('Find anomalies')")
    page.wait_for_selector("#column .kv")
    studio.shot("33-column-anomalies")
    studio.close()
    page.click(header, button="right")
    page.click(".context-menu button:has-text('Python code')")
    page.wait_for_selector("#column .column-code:not(:empty)")
    studio.shot("34-column-code")
    studio.close()


def code_panel(studio, page):
    studio.run("data.code")
    page.wait_for_selector("[data-panel=code] .code-panel:has-text('keep')")
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.resize('left', 520); m.layout.fold('datasets'); m.layout.fold('scripts'); })")
    studio.shot("35-code-panel", 1200)
    page.evaluate("() => import('./js/layout/layout.js').then(m => { ['datasets', 'scripts', 'code'].forEach((id) => m.layout.fold(id)); m.layout.resize('left', 248); })")


def versions_diff(studio, page):
    page.evaluate("() => import('./js/commands/versions.js').then(m => m.versions.save('raw'))")
    page.evaluate("(p) => import('./js/commands/scripts.js').then(m => m.scripts.apply(p))", {"steps": [{"name": "Reprice", "code": REPRICE, "enabled": True}]})
    page.wait_for_timeout(1500)
    page.evaluate("() => import('./js/commands/versions.js').then(m => m.versions.save('repriced'))")
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('versions'))")
    page.wait_for_selector("[data-panel=versions] .version")
    studio.shot("42-versions", 1200)
    page.click("[data-panel=versions] .version:has-text('raw') button:has-text('Diff')")
    page.wait_for_selector("#diff .diff-table")
    studio.shot("43-data-diff", 1500)
    page.click("#diff .diff-key-field")
    studio.shot("44-data-diff-key")
    page.click("#diff .diff-key-field")
    page.click("#diff .diff-tabs button[data-tab=spreads]")
    page.wait_for_selector("#diff .diff-spread iframe")
    studio.shot("45-data-diff-drift", 2500)
    studio.close()
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")


def runs(studio, page):
    page.evaluate("(p) => import('./js/commands/scripts.js').then(m => m.scripts.apply(p))", {"steps": [{"name": "Reprice", "code": REPRICE, "enabled": True}]})
    page.wait_for_timeout(1500)
    page.evaluate("() => import('./js/commands/runs.js').then(m => m.runs.take('repriced'))")
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.reveal('runs'); m.layout.fold('explorer'); m.layout.fold('inspector'); })")
    page.wait_for_selector("[data-panel=runs] .run")
    page.hover("[data-panel=runs] .run")
    page.click("[data-panel=runs] .run button:has-text('Replay')")
    page.wait_for_selector("[data-panel=runs] .run-verdict strong")
    page.click("[data-panel=runs] .run-environment summary")
    studio.shot("46-runs", 1200)
    page.evaluate("() => import('./js/layout/layout.js').then(m => { m.layout.fold('explorer'); m.layout.fold('inspector'); m.layout.fold('runs'); })")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.apply({ steps: [] }))")


def pipeline_flow(studio, page):
    studio.run("data.flow")
    page.click("#flow button:has-text('Run fresh')")
    page.wait_for_selector("#flow .flow-chart iframe", state="attached", timeout=90000)
    page.click("#flow .flow-tabs button:has-text('Time')")
    page.locator("#flow .flow-node.kind-filter").first.dispatch_event("pointerdown", {"button": 0})
    page.locator("#flow .flow-board").dispatch_event("pointerup")
    page.focus("#flow .flow-board")
    page.keyboard.press("0")
    studio.shot("37-pipeline-flow", 2500)
    page.click("#flow .flow-tabs button:has-text('Debugger')")
    page.click("#flow .flow-findings button:has-text('pct_change')")
    studio.shot("38-data-debugger", 800)
    page.click("#flow button:has-text('Close')")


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


def keyboard(studio, page):
    page.locator(".tile-head").nth(1).focus()
    page.keyboard.press("Shift+ArrowLeft")
    page.keyboard.press("Shift+ArrowRight")
    studio.shot("38-keyboard", 2500)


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
    keyboard(studio, page)
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('3D bar'))")


def presentation(studio, page):
    studio.run("view.present")
    page.wait_for_selector("#present:not([hidden]) .present-frame")
    page.keyboard.press("End")
    studio.shot("37-presentation", 3500)
    page.keyboard.press("Escape")
    page.wait_for_timeout(400)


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
    column_menu(studio, page)
    code_panel(studio, page)
    page.evaluate("() => import('./js/commands/processes.js').then(m => m.processes.apply([]))")
    versions_diff(studio, page)
    runs(studio, page)
    page.evaluate("(steps) => import('./js/commands/processes.js').then(m => m.processes.apply(steps))", [REGION, MARGIN])
    pipeline_flow(studio, page)
    studio.store({"mode": "chart"})
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.fold('explorer'))")
    page.evaluate("() => import('./js/layout/preferences.js').then(m => m.preferences.set('shelf.types', { open: true, height: 236 }))")
    page.click("button.family:has-text('Bar') >> nth=0")
    page.evaluate("() => document.querySelector('[data-panel=inspector] .panel-body').scrollTo(0, 0)")
    page.locator("[data-shelf=types] .shelf-grip").hover()
    studio.shot("04-chart-builder", 2500)
    page.evaluate("() => import('./js/layout/layout.js').then(m => m.layout.reveal('explorer'))")
    page.click("button.family:has-text('3D bar')")
    studio.shot("05-chart-3d", 3500)
    chart_methods(studio, page)
    chart_catalog(studio, page)
    chart_library(studio, page)
    theme_studio(studio, page)
    dashboard(studio, page)
    presentation(studio, page)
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
        "() => import('./js/views/recovery.js').then(m => { const root = document.getElementById('recovery'); root.replaceChildren(); new m.RecoveryDialog(root).ask({ datasets: 2, saved: Date.now() - 120000, project: 'C:/data/sales.sera' }); })"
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
    script_cache(studio, page)
    appearance(studio, page)
    chart_tools(studio, page)
    chart_code(studio, page)


def detached(studio, page, browser):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    page.wait_for_timeout(1500)
    studio.run("chart.detach")
    window = None
    for _ in range(40):
        window = next((p for p in browser.contexts[0].pages if "chart.html" in p.url), None)
        if window:
            break
        page.wait_for_timeout(250)
    studio.store_chart({"title": "Revenue by region, 2024"})
    window.wait_for_timeout(2500)
    path = os.path.join(studio.out, "17-windows.png")
    window.screenshot(path=path)
    shrink(path)
    print("17-windows")
    window.close()


def python(studio, page):
    studio.run("data.python")
    page.fill("#python textarea", PY)
    page.click("#python button.primary")
    page.wait_for_selector("#python .python-charts iframe", timeout=60000)
    studio.shot("19-python", 2500)
    page.click("#python button:text-is('Close')")


def plugins(studio, page):
    studio.run("view.plugins")
    page.wait_for_selector("#plugins .plugin-item")
    page.click("#plugins .plugin-item:has-text('Currency rates')")
    page.click("#plugins button.plugin-grant:has-text('Network')")
    page.wait_for_selector("#plugins button.plugin-grant[aria-pressed=true]")
    studio.shot("18-plugins")
    page.click("#plugins button:text-is('Done')")


def plugin_developer(studio, page, folder):
    source = os.path.join(folder, "unit-tools")
    shutil.copytree(os.path.join(ROOT, "docs", "plugins", "examples", "transform"), source)
    studio.run("view.plugins")
    page.fill("#plugins input.plugin-source", source)
    page.click("#plugins button:text-is('Install')")
    page.wait_for_selector("#plugins .plugin-item:has-text('Example transform')")
    page.click("#plugins button.plugin-developer")
    page.wait_for_selector("#plugins button.plugin-developer[aria-pressed=true]")
    page.click("#plugins button:text-is('Done')")
    page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.append({ name: 'Double units', code: 'table.double(\"units\");' }))")
    page.wait_for_timeout(1500)
    with open(os.path.join(source, "main.rhai"), "a") as handle:
        handle.write("\nfn triple(name) {\n    this.map(name, |v| v * 3.0);\n}\n")
    page.wait_for_selector("text=Reloaded example-transform", timeout=15000)
    for _ in range(3):
        page.evaluate("() => import('./js/commands/scripts.js').then(m => m.scripts.fresh())")
    page.wait_for_timeout(1500)
    studio.run("view.plugins")
    page.click("#plugins .plugin-item:has-text('Example transform')")
    page.wait_for_selector("#plugins .plugin-calls")
    page.locator("#plugins .plugin-calls").scroll_into_view_if_needed()
    studio.shot("46-plugin-developer", 1500)
    page.click("#plugins button.plugin-developer")
    page.click("#plugins button:text-is('Done')")


def plugin_catalog(studio, page):
    index = os.path.join(ROOT, "docs", "plugins", "catalog", "index.json")
    page.evaluate("(address) => import('./js/commands/plugins.js').then(m => m.plugins.point(address))", index)
    studio.run("view.plugins-browse")
    page.wait_for_selector("#plugins .plugin-item.listing:has-text('Pipe tables')")
    page.click("#plugins .plugin-item.listing:has-text('Example transform')")
    page.wait_for_selector("#plugins .plugin-actions button:text-is('Install')")
    page.fill("#plugins .plugin-catalog-address input", CATALOG)
    page.eval_on_selector("#plugins .plugin-catalog-address input", "input => { input.blur(); input.scrollLeft = 0; }")
    studio.shot("47-plugin-catalog", 1500)
    page.click("#plugins button:text-is('Done')")


def crashes(studio, page, folder):
    report = dict(CRASH, id="1766400000000-4242", at=int(time.time() * 1000) - 3600000)
    path = os.path.join(folder, "config", "crashes")
    os.makedirs(path, exist_ok=True)
    with open(os.path.join(path, f"{report['id']}.json"), "w") as handle:
        json.dump(report, handle)
    studio.run("view.crashes")
    page.click("#crashes .crash-list li")
    studio.shot("20-crashes")
    page.click("#crashes button:text-is('Close')")


def brand(studio, page, folder):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Bar'))")
    studio.run("chart.theme-studio")
    page.select_option("#theme-studio select[aria-label=Kind]", "brand")
    page.fill("#theme-studio input[aria-label='Theme name']", "Harbor")
    while page.locator(".studio-palette input[type=color]").count() < 3:
        page.click(".studio-palette button.tool")
    page.eval_on_selector_all(
        ".studio-palette input[type=color]",
        "(inputs) => ['#0f766e', '#f59e0b', '#be123c'].forEach((color, at) => { inputs[at].value = color; inputs[at].dispatchEvent(new Event('input', { bubbles: true })); })",
    )
    page.select_option("#theme-studio label:has-text('Font') select", "Georgia")
    page.set_input_files("#theme-studio .studio-logo input[type=file]", os.path.join(folder, "harbor.svg"))
    page.click("#theme-studio button:text-is('Save')")
    studio.shot("40-brand-kit", 2500)
    page.click("#theme-studio button:text-is('Use as brand kit')")
    page.click("#theme-studio button:text-is('Cancel')")
    studio.run("view.tab-new")
    page.click("button.family:has(span:text-is('Bar'))")
    studio.shot("41-brand-kit-chart", 2500)
    studio.run("view.tab-close")
    studio.run("chart.theme-studio")
    page.click("#theme-studio button:text-is('Stop using the brand kit')")
    page.click("#theme-studio button:text-is('Cancel')")


def notebook(studio, page, folder):
    path = os.path.join(folder, "Projects", "sales-review.ipynb").replace("\\", "/")
    page.evaluate("(p) => import('./js/commands/notebooks.js').then(m => m.notebooks.open(p))", path)
    page.wait_for_selector(".notebook-cell")
    studio.run("notebook.run-all")
    page.wait_for_selector("text=Best region:", timeout=90000)
    page.wait_for_selector(".output-table", timeout=90000)
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.select(0))")
    page.wait_for_timeout(500)
    page.evaluate("() => document.querySelector(\".notebook-cell[data-index='1']\").scrollIntoView({ block: 'start' })")
    studio.shot("21-notebook", 2500)
    studio.run("view.theme")
    studio.shot("25-notebook-dark", 2500)
    studio.run("view.theme")
    studio.run("notebook.rerun")
    page.evaluate("(text) => import('./js/commands/notebooks.js').then(m => { m.notebooks.edit(2, text); return m.notebooks.run(2, false); })", TARGET)
    page.wait_for_selector(".cell-stale", timeout=30000)
    page.evaluate("() => document.querySelector(\".notebook-cell[data-index='2']\").scrollIntoView({ block: 'start' })")
    studio.shot("22-notebook-execution", 1500)
    studio.run("notebook.rerun")
    studio.run("notebook.kernel")
    page.wait_for_selector("#kernel .kernel-list li:not(.kernel-empty)", timeout=30000)
    page.evaluate(
        "(root) => document.querySelectorAll('#kernel .kernel-list li').forEach((li) => li.querySelector('.kernel-path')?.textContent.includes(root) || li.remove())",
        os.path.basename(folder),
    )
    page.fill("#kernel input.kernel-packages", "pip")
    page.click("#kernel button:text-is('Install')")
    page.wait_for_selector("#kernel .kernel-output:has-text('Requirement already satisfied')", timeout=120000)
    studio.shot("23-notebook-kernel", 1500)
    page.click("#kernel button:text-is('Close')")
    studio.run("notebook.variables")
    page.wait_for_selector(".variables-title")
    studio.shot("24-notebook-variables", 1500)
    studio.run("notebook.variables")
    notebook_tools(studio, page)


class Reel:
    def __init__(self, page, path, width=1120):
        self.page = page
        self.path = path
        self.width = width
        self.frames = []
        self.holds = []

    def frame(self, hold=1600, wait=600):
        self.page.wait_for_timeout(wait)
        image = Image.open(io.BytesIO(self.page.screenshot())).convert("RGB")
        image = image.resize((self.width, round(image.height * self.width / image.width)), Image.LANCZOS)
        palette = self.frames[0] if self.frames else None
        self.frames.append(
            image.quantize(palette=palette, dither=Image.Dither.NONE)
            if palette
            else image.quantize(colors=192, method=Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
        )
        self.holds.append(hold)

    def save(self):
        self.frames[0].save(self.path, save_all=True, append_images=self.frames[1:], duration=self.holds, loop=0, optimize=True)
        print(os.path.basename(self.path))


def notebook_bridge(studio, page, folder):
    projects = os.path.join(folder, "Projects")
    book = os.path.join(projects, "round-trip.ipynb").replace("\\", "/")
    reel = Reel(page, os.path.join(studio.out, "notebook-round-trip.gif"))
    page.evaluate("(p) => import('./js/commands/actions.js').then(m => m.actions.openPath(p))", os.path.join(projects, "sales.csv").replace("\\", "/"))
    page.wait_for_selector("[data-panel=datasets] li.on:has-text('sales.csv')")
    page.evaluate("(p) => Promise.all([import('./js/core/ipc.js'), import('./js/commands/notebooks.js')]).then(([ipc, m]) => ipc.call('notebooks.create', { path: p }).then((made) => { m.notebooks.adopt(made); }))", book)
    studio.store({"mode": "table"})
    reel.frame(1400)
    page.evaluate("(steps) => import('./js/commands/processes.js').then(m => m.processes.apply(steps))", [REGION])
    reel.frame(1600)
    studio.run("data.notebook")
    page.fill("#send .send-variable", "sales")
    studio.shot("70-notebook-send", 1200)
    reel.frame(2200, 0)
    page.click("#send button:text-is('Send')")
    page.wait_for_selector(".notebook-cell .cell-link", timeout=60000)
    page.wait_for_selector(".notebook-cell .output-table", timeout=60000)
    reel.frame(2200)
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.add('code', m.notebooks.cells.length))")
    page.evaluate("(text) => import('./js/commands/notebooks.js').then(m => { m.notebooks.edit(1, text); return m.notebooks.run(1); })", BEST)
    page.wait_for_selector("[data-panel=datasets] li.live:has-text('best')", timeout=60000)
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.select(1))")
    page.wait_for_timeout(400)
    page.evaluate("() => document.querySelector(\".notebook-cell[data-index='1']\").scrollIntoView({ block: 'end' })")
    studio.shot("71-notebook-round-trip", 1500)
    reel.frame(2600, 0)
    page.click("[data-panel=datasets] li.live:has-text('best') .entry")
    studio.store({"mode": "table"})
    reel.frame(1800)
    studio.store({"mode": "chart"})
    page.click("button.family:has-text('Bar') >> nth=0")
    page.wait_for_selector(".chart-overlay.ready", state="attached", timeout=60000)
    reel.frame(2000, 1500)
    studio.run("chart.code")
    page.wait_for_selector("#code:not([hidden]) .code-source")
    reel.frame(1800)
    page.click("#code button:text-is('Add to notebook')")
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.run(m.notebooks.cells.length - 1))")
    page.wait_for_selector(".notebook-cell:last-child .output-frame", timeout=60000)
    page.evaluate("() => document.querySelector('.notebook-cell:last-child').scrollIntoView({ block: 'center' })")
    reel.frame(3200, 2000)
    reel.save()


def notebook_follow(studio, page):
    page.click("[data-panel=datasets] li:not(.live) .entry:has-text('sales.csv')")
    page.wait_for_selector("[data-panel=datasets] li.on:has-text('sales.csv')", state="attached")
    page.evaluate("(steps) => import('./js/commands/processes.js').then(m => m.processes.apply(steps))", [{**REGION, "value": "West"}])
    studio.store({"mode": "notebook"})
    page.wait_for_selector(".cell-link-drift")
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.select(1))")
    page.evaluate("() => { for (let node = document.querySelector('.notebook-cell'); node; node = node.parentElement) node.scrollTop = 0; }")
    studio.shot("74-notebook-follow", 4500)


def notebook_step(studio, page):
    page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.select(1))")
    studio.run("notebook.step")
    page.fill("#step .step-name-input", "top_sales")
    page.click("#step button:text-is('Make the step')")
    page.click(".notebook-step[data-step='top_sales'] button:has-text('Run')")
    page.wait_for_selector(".toast:has-text('top_sales:')", timeout=60000)
    page.evaluate("() => { for (let node = document.querySelector('.notebook-cell'); node; node = node.parentElement) node.scrollTop = 0; }")
    studio.shot("75-notebook-step", 800)
    page.click(".notebook-step[data-step='top_sales'] button:has-text('Visualize')")
    page.wait_for_selector("#flow:not([hidden])")
    page.click("#flow .dialog-actions button.primary")
    page.wait_for_function("() => { const t = document.querySelector('#flow .python-status').textContent; return t && !t.startsWith('Running'); }", timeout=120000)
    studio.shot("76-notebook-step-flow", 2500)
    page.click("#flow button:text-is('Close')")


def notebook_tools(studio, page):
    page.evaluate("() => document.querySelector('.output-table').scrollIntoView({ block: 'center' })")
    page.click(".output-table th:has-text('revenue') button")
    page.click(".output-table th:has-text('revenue') button")
    studio.shot("26-notebook-table", 1500)
    studio.run("notebook.charts")
    page.wait_for_selector("#figures .figure-item[aria-selected='true']")
    studio.shot("27-notebook-charts", 2500)
    page.click("#figures button:text-is('Close')")
    studio.run("notebook.history")
    page.wait_for_selector("#history .travel-item")
    page.eval_on_selector(
        "#history select.travel-against",
        "(select) => { const found = [...select.options].reverse().find((option) => option.text.includes('totals')); select.value = found.value; select.dispatchEvent(new Event('change')); }",
    )
    page.wait_for_selector("#history .travel-cell")
    studio.shot("28-notebook-history", 1500)
    studio.run("view.theme")
    studio.shot("29-notebook-history-dark", 1500)
    studio.run("view.theme")
    page.click("#history button:text-is('Close')")
    studio.run("notebook.report")
    page.fill("#report input.report-title", "Quarterly sales review")
    page.wait_for_timeout(1500)
    studio.shot("30-notebook-report", 3000)
    page.click("#report button:text-is('Close')")


def run_logs(studio, page):
    studio.run("view.logs")
    page.wait_for_selector("#logs .logs-table tbody tr")
    page.check("#logs label:has-text('Group by run') input")
    page.click("#logs .logs-table tbody tr:not(.logs-group) >> nth=0")
    studio.shot("44-run-logs", 1500)
    page.click("#logs .logs-tabs button:has-text('Metrics')")
    page.click("#logs .logs-lenses button:text-is('Slowest steps')")
    page.wait_for_selector("#logs .logs-chart iframe")
    studio.shot("45-run-metrics", 2500)
    page.click("#logs button:text-is('Close')")


def memory(studio, page, folder):
    path = os.path.join(folder, "Projects", "scoring.ipynb").replace("\\", "/")
    page.evaluate("(p) => import('./js/commands/notebooks.js').then(m => m.notebooks.open(p))", path)
    page.wait_for_selector(".notebook-cell")
    studio.run("notebook.run-all")
    page.wait_for_selector(".output-table", timeout=90000)
    for _ in range(3):
        page.evaluate("() => import('./js/commands/notebooks.js').then(m => m.notebooks.run(3, false))")
        page.wait_for_timeout(1000)
    studio.run("notebook.memory")
    page.wait_for_selector("#memory .memory-chart iframe", timeout=30000)
    page.wait_for_selector("#memory .memory-leaks li")
    studio.shot("36-notebook-memory", 3000)
    for tab, name in (("By run", "37-notebook-memory-steps"), ("By object", "38-notebook-memory-objects")):
        page.click(f"#memory .memory-tabs button:has-text('{tab}')")
        page.wait_for_selector("#memory .memory-chart iframe", timeout=30000)
        studio.shot(name, 3000)
    page.click("#memory button:has-text('Close')")


def hero(studio, page):
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('3D bar'))")
    studio.run("view.theme")
    studio.shot("00-hero", 4000)
    studio.run("view.theme")


def live_stream(studio, page, folder):
    path = os.path.join(folder, "bench.csv")
    with open(path, "w", newline="\n") as handle:
        handle.write("t,value\n" + "".join(f"{t},{50 + 30 * math.sin(t / 8) + 8 * math.sin(t * 1.7):.2f}\n" for t in range(600)))
    studio.run("data.stream")
    page.select_option("#stream select.stream-feed", "replay")
    page.fill("#stream input[aria-label='Address, port or path']", path.replace("\\", "/"))
    page.fill("#stream input[aria-label='Name']", "bench")
    page.click("#stream button:text-is('Start')")
    page.wait_for_selector("#stream", state="hidden")
    studio.store({"mode": "chart"})
    page.click("button.family:has(span:text-is('Line'))")
    studio.store_chart({"title": "Bench sensor, replayed"})
    studio.shot("39-live-stream", 7000)
    studio.run("data.stream-stop")


def updates(studio, page, folder):
    installer = os.path.join(folder, "Sera.Desktop_0.2.0_x64-setup.exe")
    with open(installer, "wb") as handle:
        handle.write(os.urandom(3 * 1024 * 1024 + 145000))
    with open(installer, "rb") as handle:
        digest = hashlib.sha256(handle.read()).hexdigest()
    release = dict(
        RELEASE,
        assets=[{"name": os.path.basename(installer), "browser_download_url": installer, "size": os.path.getsize(installer), "digest": f"sha256:{digest}"}],
    )
    with open(os.path.join(folder, "releases.json"), "w") as handle:
        json.dump([release], handle)
    page.click("button.entry:has(span.name:text-is('retail_sales.csv'))")
    studio.store({"mode": "table"})
    page.wait_for_selector(".toast", state="detached", timeout=10000)
    studio.run("help.updates")
    page.wait_for_selector("#updates button:text-is('Download')")
    studio.shot("42-updates", 1500)
    page.click("#updates button:text-is('Download')")
    page.wait_for_selector("#updates button:text-is('Restart now')", timeout=60000)
    studio.shot("43-updates-ready", 1500)
    page.click("#updates button:text-is('Close')")


def extras(studio, page, browser, folder):
    detached(studio, page, browser)
    python(studio, page)
    plugins(studio, page)
    plugin_developer(studio, page, folder)
    plugin_catalog(studio, page)
    crashes(studio, page, folder)
    brand(studio, page, folder)
    notebook(studio, page, folder)
    notebook_bridge(studio, page, folder)
    notebook_follow(studio, page)
    notebook_step(studio, page)
    run_logs(studio, page)
    memory(studio, page, folder)
    hero(studio, page)
    live_stream(studio, page, folder)
    updates(studio, page, folder)


def main(exe, out):
    os.makedirs(out, exist_ok=True)
    folder = tempfile.mkdtemp(prefix="sera-screenshots-", dir=os.environ.get("SERA_SCREENSHOTS_ROOT"))
    python = workspace(folder)
    process = launch(exe, folder, python)
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}")
            page = browser.contexts[0].pages[0]
            page.wait_for_timeout(3000)
            errors = []
            page.on("pageerror", lambda error: errors.append(str(error)))
            tour(Studio(page, out), page, database(folder))
            extras(Studio(page, out), page, browser, folder)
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
