import _thread
import ast
import base64
import builtins
import contextlib
import functools
import gc
import hashlib
import io
import json
import math
import os
import pickle
import reprlib
import signal
import sys
import threading
import time
import traceback
import types
from collections import Counter

CELL = "<cell>"
POLL = 0.1
SCOPES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda, ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
DEFINITIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
IMPORTS = (ast.Import, ast.ImportFrom)
MUTATIONS = (ast.Subscript, ast.Attribute)
BUILTINS = frozenset(dir(builtins)) | {"display", "_"}
TABLE = "application/vnd.sera.table+json"
ROWS = 500
HIDDEN = frozenset({"display", "In", "Out", "exit", "quit", "get_ipython"})
SKIPPED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)
LARGEST = 64 << 20
STEPS = 400
TYPES = 12
CENSUS = 20
PREVIEW = reprlib.Repr()
PREVIEW.maxother = PREVIEW.maxstring = 120
channel = sys.stdout
scope = {"__name__": "__main__"}
displayed = []
busy = threading.Lock()
working = threading.Event()
ledger = []
population = Counter()


def clean(value):
    if isinstance(value, float):
        return value if math.isfinite(value) else None
    if value is None or isinstance(value, (bool, int, str)):
        return value
    return str(value)


def pandas_frame(value):
    frame = value.to_frame() if getattr(value, "ndim", 2) == 1 else value
    named = type(frame.index).__name__ != "RangeIndex" or frame.index.name is not None
    head = frame.head(ROWS).reset_index() if named else frame.head(ROWS)
    return {
        "columns": [str(column) for column in head.columns],
        "types": [str(kind) for kind in head.dtypes],
        "rows": [[clean(cell) for cell in row] for row in head.itertuples(index=False, name=None)],
        "total": len(frame),
    }


def polars_frame(value):
    frame = value.to_frame() if type(value).__name__ == "Series" else value
    head = frame.head(ROWS)
    return {
        "columns": list(head.columns),
        "types": [str(kind) for kind in head.dtypes],
        "rows": [[clean(cell) for cell in row] for row in head.rows()],
        "total": frame.height,
    }


FRAMES = (
    ("pandas", ("DataFrame", "Series"), pandas_frame),
    ("polars", ("DataFrame", "Series"), polars_frame),
)


def framer(value):
    cls = type(value)
    root = cls.__module__.split(".")[0]
    return next((convert for library, names, convert in FRAMES if root == library and cls.__name__ in names), None)


def table(value):
    convert = framer(value)
    if convert is None:
        return None
    with contextlib.suppress(Exception):
        return convert(value)
    return None


def save(name, target):
    value = scope[name]
    convert = framer(value)
    if convert is None:
        raise TypeError(f"{name} is not a data frame")
    frame = value.to_frame() if type(value).__name__ == "Series" else value
    if convert is pandas_frame:
        named = type(frame.index).__name__ != "RangeIndex" or frame.index.name is not None
        frame.to_csv(target, index=named)
    else:
        frame.write_csv(target)
    return target


def whole(value):
    frame = value.to_frame() if type(value).__name__ == "Series" else value
    if framer(frame) is not pandas_frame:
        return frame
    named = any(name is not None for name in frame.index.names)
    frame = frame.reset_index() if named else frame
    return frame.rename(columns=str) if any(not isinstance(column, str) for column in frame.columns) else frame


def pandas_arrow(frame, target):
    frame.reset_index(drop=True).to_feather(target)


def pandas_csv(frame, target):
    frame.to_csv(target, index=False)


def polars_arrow(frame, target):
    frame.write_ipc(target, compression="uncompressed")


def polars_csv(frame, target):
    frame.write_csv(target)


WRITERS = (
    (pandas_frame, "arrow", pandas_arrow),
    (pandas_frame, "csv", pandas_csv),
    (polars_frame, "arrow", polars_arrow),
    (polars_frame, "csv", polars_csv),
)


def written(frame, folder, stem):
    convert = framer(frame)
    for owner, extension, write in WRITERS:
        if owner is not convert:
            continue
        target = os.path.join(folder, f"{stem}.{extension}")
        try:
            write(frame, target)
        except ImportError:
            continue
        return target
    raise TypeError("the data frame could not be written")


def dump(names, folder, stamp):
    frames = {name: value for name, value in kept().items() if framer(value) is not None}
    wanted = sorted(frames) if names is None else [name for name in names if name in frames]
    out = []
    for name in wanted:
        frame = whole(frames[name])
        out.append({"name": name, "file": written(frame, folder, f"{name}-{stamp}"), "rows": len(frame)})
    return {"frames": out, "alive": sorted(frames)}


def pandas_module():
    import pandas

    return pandas


def polars_module():
    import polars

    return polars


READERS = (
    ("pandas", "arrow", lambda path: pandas_module().read_feather(path)),
    ("pandas", "csv", lambda path: pandas_module().read_csv(path)),
    ("polars", "arrow", lambda path: polars_module().read_ipc(path, memory_map=False)),
    ("polars", "csv", lambda path: polars_module().read_csv(path, try_parse_dates=True)),
)
LIBRARIES = (("pandas", pandas_module), ("polars", polars_module))


def library(wanted):
    for name, module in LIBRARIES:
        if wanted in ("", name):
            with contextlib.suppress(ImportError):
                module()
                return name
    raise ImportError(f"No module named '{wanted or 'pandas'}'")


def warm(wanted):
    chosen = library(wanted)
    with contextlib.suppress(ImportError):
        import pyarrow
    return {"ready": chosen}


def load(name, path, wanted, kind):
    chosen = library(wanted)
    read = next(read for owner, form, read in READERS if owner == chosen and form == kind)
    started = time.perf_counter()
    try:
        value = read(path)
    except ImportError:
        if kind == "arrow":
            return {"missing": "arrow", "library": chosen}
        raise
    scope[name] = value
    shown = table(value)
    return {"loaded": name, "library": chosen, "elapsed": time.perf_counter() - started, "table": shown}


def bundle(value):
    data = {"text/plain": repr(value)}
    found = table(value)
    if found is not None:
        data[TABLE] = found
    html = getattr(value, "html", None)
    if isinstance(html, str):
        data["text/html"] = html
    else:
        for mime, method in (("text/html", "_repr_html_"), ("text/markdown", "_repr_markdown_"), ("image/svg+xml", "_repr_svg_")):
            render = getattr(value, method, None)
            if callable(render):
                try:
                    shown = render()
                except Exception:
                    shown = None
                if shown:
                    data[mime] = shown
    render = getattr(value, "_repr_png_", None)
    if callable(render):
        try:
            png = render()
        except Exception:
            png = None
        if png:
            data["image/png"] = base64.b64encode(png).decode("ascii")
    return data


def display(*values):
    for value in values:
        displayed.append({"output_type": "display_data", "data": bundle(value), "metadata": {}})


def figures():
    pyplot = sys.modules.get("matplotlib.pyplot")
    if pyplot is None:
        return
    for number in pyplot.get_fignums():
        buffer = io.BytesIO()
        pyplot.figure(number).savefig(buffer, format="png", bbox_inches="tight")
        displayed.append(
            {
                "output_type": "display_data",
                "data": {"image/png": base64.b64encode(buffer.getvalue()).decode("ascii"), "text/plain": "<Figure>"},
                "metadata": {},
            }
        )
    pyplot.close("all")


def failure(error):
    frames = error.__traceback__
    while frames is not None and frames.tb_frame.f_code.co_filename != CELL:
        frames = frames.tb_next
    lines = traceback.format_exception(type(error), error, frames)
    return {
        "output_type": "error",
        "ename": type(error).__name__,
        "evalue": str(error),
        "traceback": [line.rstrip("\n") for line in lines],
    }


def bound(node):
    return {child.id for child in ast.walk(node) if isinstance(child, ast.Name) and not isinstance(child.ctx, ast.Load)} | {
        child.arg for child in ast.walk(node) if isinstance(child, ast.arg)
    }


def base(node):
    while isinstance(node, MUTATIONS):
        node = node.value
    return node.id if isinstance(node, ast.Name) else None


def scan(nodes, hidden, top, found, made):
    for child in nodes:
        if isinstance(child, ast.Name):
            if isinstance(child.ctx, ast.Load):
                child.id in hidden or found.add(child.id)
            elif top:
                made.add(child.id)
        elif isinstance(child, IMPORTS):
            top and made.update((alias.asname or alias.name).split(".")[0] for alias in child.names if alias.name != "*")
        elif isinstance(child, SCOPES):
            top and isinstance(child, DEFINITIONS) and made.add(child.name)
            scan(ast.iter_child_nodes(child), hidden | bound(child), False, found, made)
        elif isinstance(child, ast.ClassDef):
            top and made.add(child.name)
            scan(ast.iter_child_nodes(child), hidden, False, found, made)
        else:
            if top and isinstance(child, MUTATIONS) and isinstance(child.ctx, ast.Store) and base(child):
                made.add(base(child))
            if top and isinstance(child, ast.AugAssign) and isinstance(child.target, ast.Name):
                found.add(child.target.id)
            scan(ast.iter_child_nodes(child), hidden, top, found, made)


def names(tree):
    reads, writes = set(), set()
    for statement in tree.body:
        found, made = set(), set()
        scan((statement,), set(), True, found, made)
        reads |= found - writes
        writes |= made
    return sorted(reads - BUILTINS), sorted(writes)


def statm():
    with open("/proc/self/statm") as pages:
        return int(pages.read().split()[1]) * os.sysconf("SC_PAGE_SIZE")


@functools.cache
def process_memory():
    import ctypes
    from ctypes import wintypes

    class Counters(ctypes.Structure):
        _fields_ = [("cb", wintypes.DWORD), ("faults", wintypes.DWORD)] + [
            (name, ctypes.c_size_t)
            for name in ("peak", "working", "quota_peak_paged", "quota_paged", "quota_peak_nonpaged", "quota_nonpaged", "pagefile", "peak_pagefile")
        ]

    kernel = ctypes.WinDLL("kernel32")
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.K32GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
    return ctypes, kernel, Counters


def working_set():
    ctypes, kernel, Counters = process_memory()
    counters = Counters()
    counters.cb = ctypes.sizeof(counters)
    kernel.K32GetProcessMemoryInfo(kernel.GetCurrentProcess(), ctypes.byref(counters), counters.cb)
    return counters.working


def peak():
    import resource

    return resource.getrusage(resource.RUSAGE_SELF).ru_maxrss


PROBES = (statm, working_set, peak)


def resident():
    for probe in PROBES:
        try:
            return int(probe())
        except Exception:
            continue
    return None


def interrupt():
    deliver = getattr(signal, "pthread_kill", None)
    deliver(threading.main_thread().ident, signal.SIGINT) if deliver else _thread.interrupt_main()


def watch(flag):
    while True:
        time.sleep(POLL)
        if os.path.exists(flag):
            with contextlib.suppress(OSError):
                os.remove(flag)
            with busy:
                working.is_set() and interrupt()


def footprint(value):
    usage = getattr(value, "memory_usage", None)
    if callable(usage):
        with contextlib.suppress(Exception):
            total = usage(index=True)
            return int(getattr(total, "sum", lambda: total)())
    nbytes = getattr(value, "nbytes", None)
    return nbytes if isinstance(nbytes, int) else sys.getsizeof(value)


def extent(value):
    shape = getattr(value, "shape", None)
    if isinstance(shape, tuple):
        return " × ".join(str(size) for size in shape)
    with contextlib.suppress(Exception):
        return str(len(value)) if not isinstance(value, (str, bytes)) else None
    return None


def named(cls):
    root = cls.__module__.split(".")[0]
    return cls.__qualname__ if root == "builtins" else f"{root}.{cls.__qualname__}"


def kind(value):
    return named(type(value))


def variables():
    rows = []
    for name, value in list(scope.items()):
        if name.startswith("_") or name in HIDDEN or isinstance(value, SKIPPED):
            continue
        with contextlib.suppress(Exception):
            rows.append(
                {
                    "name": name,
                    "type": kind(value),
                    "shape": extent(value),
                    "size": footprint(value),
                    "preview": PREVIEW.repr(value),
                    "table": framer(value) is not None,
                }
            )
    return sorted(rows, key=lambda row: row["name"].lower())


def kept():
    return {name: value for name, value in list(scope.items()) if not (name.startswith("_") or name in HIDDEN or isinstance(value, SKIPPED))}


def snapshot(target):
    saved, skipped = {}, []
    for name, value in kept().items():
        try:
            data = pickle.dumps(value, protocol=pickle.HIGHEST_PROTOCOL)
        except Exception:
            skipped.append(name)
            continue
        if len(data) > LARGEST:
            skipped.append(name)
            continue
        saved[name] = data
    with open(target, "wb") as handle:
        pickle.dump(saved, handle, protocol=pickle.HIGHEST_PROTOCOL)
    return {"saved": sorted(saved), "skipped": sorted(skipped), "bytes": os.path.getsize(target)}


def restore(source):
    with open(source, "rb") as handle:
        saved = pickle.load(handle)
    for name in kept():
        name in saved or scope.pop(name, None)
    restored, failed = [], []
    for name, data in saved.items():
        try:
            scope[name] = pickle.loads(data)
            restored.append(name)
        except Exception:
            failed.append(name)
    return {"restored": sorted(restored), "failed": sorted(failed)}


def census():
    return Counter(map(type, gc.get_objects()))


def sizes():
    found = {}
    for name, value in kept().items():
        with contextlib.suppress(Exception):
            found[name] = footprint(value)
    return found


def record(code, count, elapsed, memory, ok):
    global population
    now = census()
    grown = now - population
    population = now
    ledger.append(
        {
            "count": count,
            "digest": hashlib.sha1(code.encode("utf-8")).hexdigest()[:12],
            "label": next((line.strip()[:80] for line in code.splitlines() if line.strip()), ""),
            "elapsed": elapsed,
            "resident": memory and memory["resident"],
            "delta": memory and memory["delta"],
            "ok": ok,
            "objects": sizes(),
            "types": {named(cls): number for cls, number in grown.most_common(TYPES)},
        }
    )
    del ledger[:-STEPS]


def profile():
    living = census()
    return {
        "resident": resident(),
        "steps": ledger,
        "objects": sorted(variables(), key=lambda row: -row["size"]),
        "types": [{"type": named(cls), "count": number} for cls, number in living.most_common(CENSUS)],
    }


def stream(name, text):
    return [{"output_type": "stream", "name": name, "text": text}] if text else []


def run(code, count):
    displayed.clear()
    out, err = io.StringIO(), io.StringIO()
    result, error, reads, writes = None, None, [], []
    before = resident()
    started = time.perf_counter()
    try:
        tree = ast.parse(code, CELL, "exec")
        reads, writes = names(tree)
        last = tree.body.pop() if tree.body and isinstance(tree.body[-1], ast.Expr) else None
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            working.set()
            try:
                exec(compile(tree, CELL, "exec"), scope)
                value = eval(compile(ast.Expression(last.value), CELL, "eval"), scope) if last else None
            finally:
                with busy:
                    working.clear()
            figures()
        if value is not None and not code.rstrip().endswith(";"):
            scope["_"] = value
            result = {"output_type": "execute_result", "execution_count": count, "data": bundle(value), "metadata": {}}
    except BaseException as raised:
        error = failure(raised)
    elapsed = time.perf_counter() - started
    after = resident()
    outputs = stream("stdout", out.getvalue()) + list(displayed) + ([result] if result else []) + stream("stderr", err.getvalue()) + ([error] if error else [])
    memory = {"resident": after, "delta": after - before} if None not in (before, after) else None
    with contextlib.suppress(Exception):
        record(code, count, elapsed, memory, error is None)
    return {"count": count, "outputs": outputs, "elapsed": elapsed, "memory": memory, "reads": reads, "writes": writes, "ok": error is None}


def interrupted(count):
    return {"count": count, "outputs": [], "elapsed": 0, "memory": None, "reads": [], "writes": [], "ok": False}


def send(reply):
    while True:
        try:
            channel.write(json.dumps(reply) + "\n")
            channel.flush()
            return
        except KeyboardInterrupt:
            continue


REQUESTS = (
    ("inspect", lambda request: {"variables": variables()}),
    ("save", lambda request: {"saved": save(request["save"], request["to"])}),
    ("snapshot", lambda request: snapshot(request["snapshot"])),
    ("restore", lambda request: restore(request["restore"])),
    ("memory", lambda request: profile()),
    ("warm", lambda request: warm(request.get("library") or "")),
    ("load", lambda request: load(request["load"], request["from"], request.get("library") or "", request.get("format") or "arrow")),
    ("dump", lambda request: dump(request["dump"] if isinstance(request["dump"], list) else None, request["to"], request["stamp"])),
)


def answer(request):
    for key, handle in REQUESTS:
        if request.get(key):
            try:
                return {"id": request["id"], **handle(request)}
            except Exception as error:
                return {"id": request["id"], "error": f"{type(error).__name__}: {error}"}
    return None


def main():
    os.environ.setdefault("MPLBACKEND", "Agg")
    scope["display"] = display
    sys.stdin.reconfigure(encoding="utf-8")
    sys.argv[1:] and threading.Thread(target=watch, args=(sys.argv[1],), daemon=True).start()
    count = 0
    for line in sys.stdin:
        request = json.loads(line)
        reply = answer(request)
        if reply is not None:
            send(reply)
            continue
        count += 1
        try:
            reply = run(request["code"], count)
        except KeyboardInterrupt:
            reply = interrupted(count)
        reply["id"] = request["id"]
        send(reply)


main()
