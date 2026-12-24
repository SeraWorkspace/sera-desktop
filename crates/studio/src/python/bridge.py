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


def whole(value):
    frame = value.to_frame() if type(value).__name__ == "Series" else value
    if type(frame).__module__.split(".")[0] == "pandas":
        named = any(name is not None for name in frame.index.names)
        frame = frame.reset_index() if named else frame
        return frame.rename(columns=str) if any(not isinstance(c, str) for c in frame.columns) else frame
    return frame


WRITERS = (
    ("pandas", "arrow", lambda frame, target: frame.reset_index(drop=True).to_feather(target)),
    ("pandas", "csv", lambda frame, target: frame.to_csv(target, index=False)),
    ("polars", "arrow", lambda frame, target: frame.write_ipc(target, compression="uncompressed")),
    ("polars", "csv", lambda frame, target: frame.write_csv(target)),
)


def framed(value):
    root = type(value).__module__.split(".")[0]
    return root if root in ("pandas", "polars") and type(value).__name__ in ("DataFrame", "Series") else None


def returned(scope, output):
    if "result" not in scope:
        return None
    value = scope["result"]
    library = framed(value)
    if library is None:
        return {"skipped": type(value).__name__}
    frame = whole(value)
    for owner, extension, write in WRITERS:
        if owner != library:
            continue
        target = os.path.join(output, f"result.{extension}")
        try:
            write(frame, target)
        except ImportError:
            continue
        return {"file": f"result.{extension}", "rows": len(frame)}
    return {"skipped": type(value).__name__}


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
    found = None if failed else returned(scope, output)
    if found is not None:
        with open(os.path.join(output, "result.json"), "w", encoding="utf-8") as handle:
            json.dump(found, handle)
    sys.exit(1 if failed else 0)


main()
