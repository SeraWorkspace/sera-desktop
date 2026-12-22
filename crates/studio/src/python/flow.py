import ast
import builtins
import contextlib
import csv
import hashlib
import io
import json
import math
import os
import pickle
import sys
import time
import traceback
import tracemalloc
import types

SOURCE = "script.py"
HEAD = 20
WIDTH = 60
SNAPSHOT = 256 << 20
BUILTINS = frozenset(dir(builtins))
SKIPPED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)
IMPORTS = (ast.Import, ast.ImportFrom)
DEFINITIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
MUTATIONS = (ast.Subscript, ast.Attribute)
PLAN = ("title", "role", "line", "end", "code", "reads", "writes")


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


def kind(value):
    cls = type(value)
    root = cls.__module__.split(".")[0]
    return cls.__qualname__ if root == "builtins" else f"{root}.{cls.__qualname__}"


def tabular(value):
    shape = getattr(value, "shape", None)
    return isinstance(shape, tuple) and len(shape) == 2 and hasattr(value, "columns") and not isinstance(value, type)


def signature(value):
    with contextlib.suppress(Exception):
        return (id(value), tuple(value.shape), tuple(str(c) for c in value.columns))
    return (id(value),)


def plain(value):
    if value is None or isinstance(value, (bool, int, str)):
        return value
    if isinstance(value, float):
        return value if math.isfinite(value) else str(value)
    item = getattr(value, "item", None)
    if callable(item):
        with contextlib.suppress(Exception):
            return plain(item())
    return str(value)


def head(value):
    with contextlib.suppress(Exception):
        return [[plain(cell) for cell in row] for row in value.head(HEAD).itertuples(index=False, name=None)]
    with contextlib.suppress(Exception):
        return [[plain(cell) for cell in row] for row in value.head(HEAD).rows()]
    return []


def nulls(value):
    with contextlib.suppress(Exception):
        return [int(n) for n in value.isna().sum().tolist()]
    with contextlib.suppress(Exception):
        return [int(n) for n in value.null_count().row(0)]
    return [0] * len(value.columns)


def endless(column):
    check = getattr(column, "is_infinite", None)
    if callable(check):
        return int(check().sum())
    import numpy

    return int(numpy.isinf(column.to_numpy(dtype="float64", na_value=numpy.nan)).sum())


def infinite(value):
    counts = []
    for name in value.columns:
        found = 0
        with contextlib.suppress(Exception):
            found = endless(value[name])
        counts.append(found)
    return counts


def footprint(value):
    with contextlib.suppress(Exception):
        return int(value.memory_usage(index=True, deep=True).sum())
    with contextlib.suppress(Exception):
        return int(value.estimated_size())
    return sys.getsizeof(value)


def describe(name, value):
    columns = zip(value.columns, [str(t) for t in list(value.dtypes)], nulls(value), infinite(value))
    return {
        "name": name,
        "type": kind(value),
        "rows": int(value.shape[0]),
        "bytes": footprint(value),
        "columns": [{"name": str(c), "dtype": d, "nulls": n, "infinite": i} for c, d, n, i in columns],
        "head": head(value),
    }


def rooted(node):
    while isinstance(node, MUTATIONS):
        node = node.value
    return node.id if isinstance(node, ast.Name) else None


def names(statements):
    reads, writes = set(), set()
    for statement in statements:
        for child in ast.walk(statement):
            if isinstance(child, ast.Name):
                (reads if isinstance(child.ctx, ast.Load) else writes).add(child.id)
            elif isinstance(child, IMPORTS):
                writes.update((alias.asname or alias.name).split(".")[0] for alias in child.names if alias.name != "*")
            elif isinstance(child, DEFINITIONS):
                writes.add(child.name)
            elif isinstance(child, MUTATIONS) and isinstance(child.ctx, (ast.Store, ast.Del)) and rooted(child):
                writes.add(rooted(child))
            elif isinstance(child, ast.Call) and isinstance(child.func, ast.Attribute) and rooted(child.func.value):
                any(word.arg == "inplace" for word in child.keywords) and writes.add(rooted(child.func.value))
    return reads - BUILTINS, writes


def titled(lines, statement):
    above = lines[statement.lineno - 2].strip() if statement.lineno > 1 else ""
    if above.startswith("#") and above.lstrip("#").strip():
        return above.lstrip("#").strip()
    first = lines[statement.lineno - 1].strip()
    return first if len(first) <= WIDTH else first[: WIDTH - 1] + "…"


def role(statement):
    return "import" if isinstance(statement, IMPORTS) else "define" if isinstance(statement, DEFINITIONS) else "step"


def blocks(code, tree):
    lines = code.splitlines()
    grouped = []
    for statement in tree.body:
        if role(statement) == "import" and grouped and grouped[-1]["role"] == "import":
            grouped[-1]["statements"].append(statement)
            continue
        title = "Imports" if role(statement) == "import" else titled(lines, statement)
        grouped.append({"role": role(statement), "statements": [statement], "title": title})
    for block in grouped:
        first, last = block["statements"][0], block["statements"][-1]
        block["line"], block["end"] = first.lineno, last.end_lineno
        block["code"] = "\n".join(lines[first.lineno - 1 : last.end_lineno])
        reads, writes = names(block["statements"])
        block["reads"], block["writes"] = sorted(reads), sorted(writes)
    return grouped


def keys(seed, grouped):
    digest = hashlib.sha1(seed.encode())
    found = []
    for block in grouped:
        digest.update(block["code"].encode() + b"\0")
        found.append(digest.hexdigest()[:20])
    return found


def ports(scope, wanted):
    return [{"name": name, "type": kind(scope[name])} for name in sorted(wanted) if name in scope and name != "show"]


def keepable(scope):
    return {
        name: value
        for name, value in scope.items()
        if not name.startswith("_") and name != "show" and not isinstance(value, SKIPPED)
    }


def kept(cache, key, extension):
    return os.path.join(cache, f"{key}.{extension}")


def snapshot(cache, key, scope, record):
    try:
        data = pickle.dumps(keepable(scope), protocol=pickle.HIGHEST_PROTOCOL)
    except Exception:
        return
    if len(data) > SNAPSHOT:
        return
    with open(kept(cache, key, "pickle"), "wb") as handle:
        handle.write(data)
    with open(kept(cache, key, "json"), "w", encoding="utf-8") as handle:
        json.dump(record, handle)


def resumable(cache, found, grouped, start):
    last = -1
    for at, key in enumerate(found[:start]):
        if grouped[at]["role"] != "step":
            continue
        if not os.path.exists(kept(cache, key, "pickle")):
            break
        last = at
    return last


def forget(cache, found, start):
    for key in found[start:]:
        for extension in ("pickle", "json"):
            with contextlib.suppress(OSError):
                os.remove(kept(cache, key, extension))


def failure(error):
    frames = error.__traceback__
    while frames is not None and frames.tb_frame.f_code.co_filename != SOURCE:
        frames = frames.tb_next
    line = getattr(error, "lineno", None) if isinstance(error, SyntaxError) else None
    walk = frames
    while walk is not None:
        line = walk.tb_lineno if walk.tb_frame.f_code.co_filename == SOURCE else line
        walk = walk.tb_next
    trace = "".join(traceback.format_exception(type(error), error, frames))
    return {"name": type(error).__name__, "message": str(error), "line": line, "trace": trace}


def emit(handle, record):
    handle.write(json.dumps(record) + "\n")
    handle.flush()


def measure(traced):
    if not traced:
        tracemalloc.is_tracing() and tracemalloc.stop()
        return 0
    tracemalloc.is_tracing() or tracemalloc.start()
    hasattr(tracemalloc, "reset_peak") and tracemalloc.reset_peak()
    return tracemalloc.get_traced_memory()[0]


def execute(block, scope, out, err):
    before = {name: signature(value) for name, value in scope.items() if tabular(value)}
    reads, writes = names(block["statements"])
    inputs = ports(scope, reads)
    traced = block["role"] == "step"
    base = measure(traced)
    started = time.perf_counter()
    error = None
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            exec(compile(ast.Module(body=block["statements"], type_ignores=[]), SOURCE, "exec"), scope)
        except Exception as raised:
            error = failure(raised)
    elapsed = time.perf_counter() - started
    current, peak = tracemalloc.get_traced_memory() if traced else (0, 0)
    changed = {name for name, value in scope.items() if tabular(value) and before.get(name) != signature(value)}
    written = {name for name in (writes & set(scope)) | changed if not name.startswith("_")}
    return {
        "elapsed": elapsed,
        "memory": {"peak": max(0, peak - base), "delta": current - base} if traced else None,
        "reads": inputs,
        "writes": ports(scope, written),
        "frames": [describe(name, scope[name]) for name in sorted(written) if tabular(scope[name])],
        "ok": error is None,
        "error": error,
    }


def charts(output, shown):
    listed = []
    for index, (title, html) in enumerate(shown):
        name = f"chart-{index}.html"
        with open(os.path.join(output, name), "w", encoding="utf-8") as handle:
            handle.write(html)
        listed.append({"title": title, "file": name})
    with open(os.path.join(output, "charts.json"), "w", encoding="utf-8") as handle:
        json.dump(listed, handle)


def trace(handle, code, scope, cache, seed, start, out, err):
    try:
        tree = ast.parse(code, SOURCE, "exec")
    except SyntaxError as error:
        emit(handle, {"plan": [], "given": []})
        emit(handle, {"index": 0, "title": "Syntax error", "role": "step", "line": error.lineno, "end": error.lineno, "ok": False, "error": failure(error), "cached": False})
        return False
    grouped = blocks(code, tree)
    found = keys(seed, grouped)
    start = len(grouped) if start < 0 else start
    forget(cache, found, start)
    given = [describe(name, value) for name, value in scope.items() if tabular(value)]
    emit(handle, {"plan": [{key: block[key] for key in PLAN} for block in grouped], "given": given})
    resume = resumable(cache, found, grouped, start)
    for index, block in enumerate(grouped):
        facts = {"index": index, "title": block["title"], "role": block["role"], "line": block["line"], "end": block["end"], "key": found[index]}
        if index <= resume and block["role"] == "step":
            with open(kept(cache, found[index], "json"), encoding="utf-8") as saved:
                emit(handle, {**json.load(saved), **facts, "cached": True})
            if index == resume:
                with open(kept(cache, found[index], "pickle"), "rb") as saved:
                    scope.update(pickle.load(saved))
            continue
        record = {**facts, **execute(block, scope, out, err), "cached": False}
        emit(handle, record)
        if not record["ok"]:
            return False
        block["role"] == "step" and snapshot(cache, found[index], scope, record)
    return True


def main():
    source, table, output, cache, seed, start = sys.argv[1:7]
    os.makedirs(cache, exist_ok=True)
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
    out, err = io.StringIO(), io.StringIO()
    with open(os.path.join(output, "steps.jsonl"), "w", encoding="utf-8") as handle:
        ok = trace(handle, code, scope, cache, seed, int(start), out, err)
    tracemalloc.is_tracing() and tracemalloc.stop()
    sys.stdout.write(out.getvalue())
    sys.stderr.write(err.getvalue())
    charts(output, shown)
    sys.exit(0 if ok else 1)


main()
