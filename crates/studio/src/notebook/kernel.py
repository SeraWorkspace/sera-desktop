import _thread
import ast
import base64
import builtins
import contextlib
import io
import json
import os
import reprlib
import signal
import sys
import threading
import time
import traceback
import types

CELL = "<cell>"
POLL = 0.1
SCOPES = (ast.FunctionDef, ast.AsyncFunctionDef, ast.Lambda, ast.ListComp, ast.SetComp, ast.DictComp, ast.GeneratorExp)
DEFINITIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
IMPORTS = (ast.Import, ast.ImportFrom)
MUTATIONS = (ast.Subscript, ast.Attribute)
BUILTINS = frozenset(dir(builtins)) | {"display", "_"}
HIDDEN = frozenset({"display", "In", "Out", "exit", "quit", "get_ipython"})
SKIPPED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)
PREVIEW = reprlib.Repr()
PREVIEW.maxother = PREVIEW.maxstring = 120
channel = sys.stdout
scope = {"__name__": "__main__"}
displayed = []
busy = threading.Lock()
working = threading.Event()


def bundle(value):
    data = {"text/plain": repr(value)}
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


def working_set():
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


def kind(value):
    cls = type(value)
    root = cls.__module__.split(".")[0]
    return cls.__qualname__ if root == "builtins" else f"{root}.{cls.__qualname__}"


def variables():
    rows = []
    for name, value in list(scope.items()):
        if name.startswith("_") or name in HIDDEN or isinstance(value, SKIPPED):
            continue
        with contextlib.suppress(Exception):
            rows.append({"name": name, "type": kind(value), "shape": extent(value), "size": footprint(value), "preview": PREVIEW.repr(value)})
    return sorted(rows, key=lambda row: row["name"].lower())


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


def main():
    os.environ.setdefault("MPLBACKEND", "Agg")
    scope["display"] = display
    sys.stdin.reconfigure(encoding="utf-8")
    sys.argv[1:] and threading.Thread(target=watch, args=(sys.argv[1],), daemon=True).start()
    count = 0
    for line in sys.stdin:
        request = json.loads(line)
        if request.get("inspect"):
            send({"id": request["id"], "variables": variables()})
            continue
        count += 1
        try:
            reply = run(request["code"], count)
        except KeyboardInterrupt:
            reply = interrupted(count)
        reply["id"] = request["id"]
        send(reply)


main()
