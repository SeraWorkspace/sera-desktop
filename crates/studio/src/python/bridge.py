import csv
import json
import os
import sys
import traceback


def number(value):
    if value == "":
        return None
    try:
        return float(value)
    except ValueError:
        return value


def load(path):
    with open(path, newline="", encoding="utf-8") as handle:
        return [{key: number(value) for key, value in row.items()} for row in csv.DictReader(handle)]


def frame(path):
    try:
        import pandas
    except ImportError:
        return None
    return pandas.read_csv(path)


def markup(chart):
    html = getattr(chart, "html", None)
    if isinstance(html, str):
        return html
    if hasattr(chart, "_repr_html_"):
        return chart._repr_html_()
    return str(chart)


def charted(scope):
    return [
        (name, value.html)
        for name, value in scope.items()
        if not name.startswith("_") and isinstance(getattr(value, "html", None), str)
    ]


def main():
    source, table, output = sys.argv[1:4]
    shown = []
    code = open(source, encoding="utf-8").read()
    scope = {
        "__name__": "__main__",
        "table_path": table,
        "rows": load(table),
        "show": lambda chart, title=None: shown.append((title or f"Chart {len(shown) + 1}", markup(chart))),
    }
    if "df" in code:
        scope["df"] = frame(table)
    failed = False
    try:
        exec(compile(code, "script.py", "exec"), scope)
    except Exception as error:
        traceback.print_exception(type(error), error, error.__traceback__.tb_next)
        failed = True
    charts = []
    for index, (title, html) in enumerate(shown or charted(scope)):
        name = f"chart-{index}.html"
        with open(os.path.join(output, name), "w", encoding="utf-8") as handle:
            handle.write(html)
        charts.append({"title": title, "file": name})
    with open(os.path.join(output, "charts.json"), "w", encoding="utf-8") as handle:
        json.dump(charts, handle)
    sys.exit(1 if failed else 0)


main()
