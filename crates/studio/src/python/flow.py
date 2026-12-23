import ast
import builtins
import contextlib
import csv
import hashlib
import importlib.abc
import importlib.util
import io
import json
import math
import operator
import os
import pickle
import sys
import sysconfig
import time
import traceback
import tracemalloc
import types
import weakref

SOURCE = "script.py"
HOOK = "__flow__"
HEAD = 20
WIDTH = 48
SNAPSHOT = 256 << 20
TRACKED = 1000
KEPT = 20000
UNIQUE = 2_000_000
WAIT = 0.1
CONTROL = "control.txt"
BUILTINS = frozenset(dir(builtins))
SKIPPED = (types.ModuleType, types.FunctionType, types.BuiltinFunctionType, type)
METHODS = (types.MethodType, types.BuiltinMethodType)
PLAIN = (bool, int, float, complex, str, bytes, type(None))
IMPORTS = (ast.Import, ast.ImportFrom)
DEFINITIONS = (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)
MUTATIONS = (ast.Subscript, ast.Attribute)
MARK = "%%"
OPERATORS = {
    ast.Add: "add",
    ast.Sub: "sub",
    ast.Mult: "mul",
    ast.Div: "truediv",
    ast.FloorDiv: "floordiv",
    ast.Mod: "mod",
    ast.Pow: "pow",
    ast.MatMult: "matmul",
    ast.BitAnd: "and_",
    ast.BitOr: "or_",
    ast.BitXor: "xor",
    ast.LShift: "lshift",
    ast.RShift: "rshift",
    ast.Eq: "eq",
    ast.NotEq: "ne",
    ast.Lt: "lt",
    ast.LtE: "le",
    ast.Gt: "gt",
    ast.GtE: "ge",
    ast.USub: "neg",
    ast.Invert: "invert",
}
LIBRARIES = tuple(
    os.path.normcase(os.path.realpath(path))
    for path in {sysconfig.get_paths().get(key) for key in ("stdlib", "platstdlib", "purelib", "platlib")}
    if path
)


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


def data(value):
    if value is None or isinstance(value, PLAIN + SKIPPED) or type(value).__module__ == "builtins":
        return False
    with contextlib.suppress(Exception):
        if isinstance(getattr(value, "shape", None), tuple) or isinstance(getattr(value, "ngroups", None), int):
            return True
    with contextlib.suppress(Exception):
        return isinstance(getattr(value, "columns", None), (list, tuple))
    return False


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


def duplicates(value):
    if value.shape[0] > UNIQUE:
        return None
    with contextlib.suppress(Exception):
        return int(value.duplicated().sum())
    with contextlib.suppress(Exception):
        return int(value.shape[0] - value.n_unique())
    return None


def footprint(value):
    with contextlib.suppress(Exception):
        return int(value.memory_usage(index=True, deep=True).sum())
    with contextlib.suppress(Exception):
        return int(value.estimated_size())
    with contextlib.suppress(Exception):
        return int(value.nbytes)
    return sys.getsizeof(value)


def table(name, value):
    columns = zip(value.columns, [str(t) for t in list(value.dtypes)], nulls(value), infinite(value))
    return {
        "name": name,
        "type": kind(value),
        "rows": int(value.shape[0]),
        "bytes": footprint(value),
        "duplicates": duplicates(value),
        "columns": [{"name": str(c), "dtype": d, "nulls": n, "infinite": i} for c, d, n, i in columns],
        "head": head(value),
    }


def framed(value):
    with contextlib.suppress(Exception):
        made = value.to_frame(name=getattr(value, "name", None) or "value")
        if tabular(made):
            return made
    with contextlib.suppress(Exception):
        import pandas

        if getattr(value, "ndim", 0) in (1, 2) and kind(value).startswith("numpy."):
            return pandas.DataFrame(value)
    return None


def describe(name, value):
    with contextlib.suppress(Exception):
        if tabular(value):
            return table(name, value)
        made = framed(value)
        if made is not None:
            return {**table(name, made), "type": kind(value)}
    found = {"name": name, "type": kind(value)}
    with contextlib.suppress(Exception):
        found["size"] = len(value)
    with contextlib.suppress(Exception):
        found["groups"] = int(value.ngroups)
    if isinstance(value, PLAIN):
        found["value"] = str(value) if isinstance(value, (bytes, complex)) else plain(value)
    elif not data(value):
        text = repr(value)
        found["value"] = text if len(text) <= 200 else text[:199] + "…"
    return found


def rooted(node):
    while isinstance(node, MUTATIONS):
        node = node.value
    return node.id if isinstance(node, ast.Name) else None


def names(statements):
    reads, writes = set(), set()
    for statement in statements:
        if isinstance(statement, ast.Expr) and isinstance(statement.value, ast.Call):
            target = statement.value.func
            isinstance(target, ast.Attribute) and rooted(target.value) and writes.add(rooted(target.value))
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


def clipped(text):
    text = " ".join(text.split())
    return text if len(text) <= WIDTH else text[: WIDTH - 1] + "…"


def callee(func):
    if isinstance(func, ast.Attribute):
        return func.attr
    if isinstance(func, ast.Name):
        return func.id
    if isinstance(func, ast.Call):
        return callee(func.func)
    return type(func).__name__.lower()


def hook(name):
    return ast.Attribute(value=ast.Name(id=HOOK, ctx=ast.Load()), attr=name, ctx=ast.Load())


def keyed(node):
    if isinstance(node, ast.Slice):
        parts = [part or ast.Constant(None) for part in (node.lower, node.upper, node.step)]
        return ast.copy_location(ast.Call(func=ast.Name(id="slice", ctx=ast.Load()), args=parts, keywords=[]), node)
    if isinstance(node, ast.Tuple):
        return ast.copy_location(ast.Tuple(elts=[keyed(e) for e in node.elts], ctx=ast.Load()), node)
    return node


def site_of(node):
    if (
        isinstance(node, ast.Call)
        and isinstance(node.func, ast.Attribute)
        and isinstance(node.func.value, ast.Name)
        and node.func.value.id == HOOK
        and node.args
        and isinstance(node.args[0], ast.Constant)
    ):
        return node.args[0].value
    return None


def nearest(nodes):
    found, pending = [], list(nodes)
    while pending:
        node = pending.pop(0)
        site = site_of(node)
        if site is not None:
            found.append(site)
        elif isinstance(node, ast.AST):
            pending.extend(ast.iter_child_nodes(node))
    return found


def loaded(nodes):
    found, pending = set(), list(nodes)
    while pending:
        node = pending.pop()
        if site_of(node) is not None:
            continue
        if isinstance(node, ast.Name) and isinstance(node.ctx, ast.Load) and node.id != HOOK:
            found.add(node.id)
        pending.extend(ast.iter_child_nodes(node))
    return found - BUILTINS


def digest(*parts):
    return hashlib.sha1("\0".join(str(part) for part in parts).encode()).hexdigest()[:8]


class Instrument(ast.NodeTransformer):
    def __init__(self, sites, code, file):
        self.sites = sites
        self.code = code
        self.file = file
        self.functions = []
        self.prefix = digest(file, code)
        self.count = 0
        self.statement = None
        self.section = None

    def site(self, node, role, name, parts):
        site = f"{self.prefix}.{self.count}"
        self.count += 1
        segment = ast.get_source_segment(self.code, node) or name
        inner = node.func.value if isinstance(node, ast.Call) and isinstance(node.func, ast.Attribute) else None
        inner = node.value if isinstance(node, ast.Subscript) else inner
        chained = inner is not None and not isinstance(inner, (ast.Name, ast.Attribute))
        short = self.short(node, name) if chained or len(" ".join(segment.split())) > WIDTH else segment
        self.sites.append(
            {
                "id": site,
                "role": role,
                "name": name,
                "label": clipped(short),
                "code": segment,
                "file": self.file,
                "line": node.lineno,
                "end": node.end_lineno,
                "function": ".".join(self.functions) or None,
                "statement": self.statement,
                "section": self.section,
                "children": nearest(parts),
                "names": sorted(loaded(parts)),
            }
        )
        return ast.Constant(site)

    def text(self, node):
        return ast.get_source_segment(self.code, node) or ""

    def short(self, node, name):
        if isinstance(node, ast.Call):
            words = [f"{w.arg}={self.text(w.value)}" if w.arg else f"**{self.text(w.value)}" for w in node.keywords]
            owner = node.func.value if isinstance(node.func, ast.Attribute) else None
            dot = f"{owner.id}." if isinstance(owner, ast.Name) else "." if owner is not None else ""
            return f"{dot}{name}({', '.join([self.text(a) for a in node.args] + words)})"
        if isinstance(node, ast.Subscript):
            return f"[{self.text(node.slice)}]"
        return " ".join(self.text(node).split())

    def wrapped(self, node, name, args, keywords=()):
        return ast.copy_location(ast.Call(func=hook(name), args=args, keywords=list(keywords)), node)

    def visit_Lambda(self, node):
        return node

    def visit_arguments(self, node):
        node.defaults = [self.visit(d) for d in node.defaults]
        node.kw_defaults = [d and self.visit(d) for d in node.kw_defaults]
        return node

    def visit_FunctionDef(self, node):
        node.decorator_list = [self.visit(d) for d in node.decorator_list]
        node.args = self.visit(node.args)
        self.functions.append(node.name)
        node.body = [self.visit(statement) for statement in node.body]
        self.functions.pop()
        return node

    visit_AsyncFunctionDef = visit_FunctionDef

    def visit_ClassDef(self, node):
        self.functions.append(node.name)
        self.generic_visit(node)
        self.functions.pop()
        return node

    def visit_AnnAssign(self, node):
        node.value = node.value and self.visit(node.value)
        return node

    def visit_Call(self, node):
        self.generic_visit(node)
        if isinstance(node.func, ast.Name) and node.func.id in BUILTINS:
            return node
        parts = [node.func, *node.args, *[word.value for word in node.keywords]]
        site = self.site(node, "call", callee(node.func), parts)
        return self.wrapped(node, "call", [site, node.func, *node.args], node.keywords)

    def visit_Subscript(self, node):
        self.generic_visit(node)
        if not isinstance(node.ctx, ast.Load):
            return node
        key = keyed(node.slice)
        site = self.site(node, "item", "[]", [node.value, key])
        return self.wrapped(node, "item", [site, node.value, key])

    def visit_BinOp(self, node):
        self.generic_visit(node)
        name = OPERATORS.get(type(node.op))
        if name is None:
            return node
        site = self.site(node, "operator", name, [node.left, node.right])
        return self.wrapped(node, "operate", [site, ast.Constant(name), node.left, node.right])

    def visit_Compare(self, node):
        self.generic_visit(node)
        name = OPERATORS.get(type(node.ops[0])) if len(node.ops) == 1 else None
        if name is None:
            return node
        site = self.site(node, "operator", name, [node.left, node.comparators[0]])
        return self.wrapped(node, "operate", [site, ast.Constant(name), node.left, node.comparators[0]])

    def visit_UnaryOp(self, node):
        self.generic_visit(node)
        name = OPERATORS.get(type(node.op))
        if name is None:
            return node
        site = self.site(node, "operator", name, [node.operand])
        return self.wrapped(node, "unary", [site, ast.Constant(name), node.operand])

    def visit_Assign(self, node):
        target = node.targets[0]
        if len(node.targets) != 1 or not isinstance(target, ast.Subscript):
            self.generic_visit(node)
            return node
        node.value = self.visit(node.value)
        target.value = self.visit(target.value)
        key = keyed(self.visit(target.slice))
        site = self.site(node, "store", "=", [node.value, target.value, key])
        self.sites[-1]["label"] = clipped((ast.get_source_segment(self.code, target) or "") + " = …")
        return ast.copy_location(ast.Expr(value=self.wrapped(node, "store", [site, node.value, target.value, key])), node)


def comment(lines, number):
    text = lines[number - 1].strip() if 0 < number <= len(lines) else ""
    if not text.startswith("#"):
        return None
    text = text.lstrip("#").strip()
    return text[len(MARK) :].strip() if text.startswith(MARK) else text


def titled(lines, statement, previous):
    marked = [
        comment(lines, n)
        for n in range(previous + 1, statement.lineno)
        if lines[n - 1].strip().startswith("#") and lines[n - 1].strip().lstrip("#").strip().startswith(MARK)
    ]
    if marked:
        return marked[-1] or clipped(lines[statement.lineno - 1])
    above = statement.lineno - 1
    return comment(lines, above) or None if above > previous else None


def role(statement):
    return "import" if isinstance(statement, IMPORTS) else "define" if isinstance(statement, DEFINITIONS) else "step"


def plan(code, file=SOURCE):
    tree = ast.parse(code, file, "exec")
    lines = code.splitlines()
    sites, statements, sections, counts = [], [], [], {}
    instrument = Instrument(sites, code, file)
    previous = 0
    for index, statement in enumerate(tree.body):
        title = titled(lines, statement, previous)
        if title is not None or not sections:
            sections.append(
                {"index": len(sections), "title": title or clipped(lines[statement.lineno - 1]), "line": statement.lineno}
            )
        previous = statement.end_lineno
        text = "\n".join(lines[statement.lineno - 1 : statement.end_lineno])
        counts[text] = counts.get(text, -1) + 1
        instrument.prefix, instrument.count = digest(text, counts[text]), 0
        instrument.statement, instrument.section = index, len(sections) - 1
        reads, writes = names([statement])
        first = len(sites)
        tree.body[index] = instrument.visit(statement)
        statements.append(
            {
                "index": index,
                "node": f"s{instrument.prefix}",
                "role": role(statement),
                "section": len(sections) - 1,
                "line": statement.lineno,
                "end": statement.end_lineno,
                "code": text,
                "title": clipped(lines[statement.lineno - 1]),
                "reads": sorted(reads),
                "writes": sorted(writes),
                "sites": [site["id"] for site in sites[first:]],
            }
        )
    ast.fix_missing_locations(tree)
    return tree, {"sections": sections, "statements": statements, "sites": sites}


def library(path):
    path = os.path.normcase(os.path.realpath(path))
    return any(path.startswith(root) for root in LIBRARIES)


class Loader(importlib.abc.Loader):
    def __init__(self, flow, path):
        self.flow, self.path = flow, path

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        code = open(self.path, encoding="utf-8").read()
        name = os.path.relpath(self.path).replace(os.sep, "/")
        before = len(self.flow.sites)
        instrument = Instrument(self.flow.sites, code, name)
        instrument.section = module.__name__
        tree = instrument.visit(ast.parse(code, name, "exec"))
        ast.fix_missing_locations(tree)
        self.flow.emit({"sites": self.flow.sites[before:], "module": module.__name__, "file": name})
        self.flow.files.add(name)
        module.__dict__[HOOK] = self.flow
        exec(compile(tree, name, "exec"), module.__dict__)


class Finder(importlib.abc.MetaPathFinder):
    def __init__(self, flow, folder):
        self.flow, self.folder = flow, os.path.normcase(os.path.realpath(folder))

    def find_spec(self, fullname, path, target=None):
        if fullname.split(".")[0] in sys.builtin_module_names:
            return None
        sys.meta_path.remove(self)
        try:
            spec = importlib.util.find_spec(fullname)
        except Exception:
            spec = None
        finally:
            sys.meta_path.insert(0, self)
        origin = getattr(spec, "origin", None)
        if not origin or not origin.endswith(".py") or library(origin):
            return None
        if not os.path.normcase(os.path.realpath(origin)).startswith(self.folder):
            return None
        return importlib.util.spec_from_file_location(
            fullname, origin, loader=Loader(self.flow, origin), submodule_search_locations=spec.submodule_search_locations
        )


class Stopped(BaseException):
    pass


class Flow:
    def __init__(self, handle, output, breaks, memory):
        self.handle = handle
        self.output = output
        self.breaks = set(breaks)
        self.memory = memory
        self.sites = []
        self.files = {SOURCE}
        self.nodes = {}
        self.made = {}
        self.seen = {}
        self.blamed = set()
        self.touched = []
        self.stack = []
        self.stepping = False

    def emit(self, record):
        self.handle.write(json.dumps(record) + "\n")
        self.handle.flush()

    def begin(self):
        if not self.memory:
            return None
        current, peak = tracemalloc.get_traced_memory()
        if self.stack:
            self.stack[-1][0] = max(self.stack[-1][0], peak)
        hasattr(tracemalloc, "reset_peak") and tracemalloc.reset_peak()
        self.stack.append([0])
        return current

    def end(self, base):
        if base is None:
            return 0
        own = self.stack.pop()[0]
        peak = max(own, tracemalloc.get_traced_memory()[1])
        if self.stack:
            self.stack[-1][0] = max(self.stack[-1][0], peak)
        return max(0, peak - base)

    def origin(self, value):
        found = self.made.get(id(value))
        if found is not None:
            node, ref = found
            if (ref() if isinstance(ref, weakref.ref) else ref) is value:
                return node
        if isinstance(value, PLAIN + SKIPPED):
            return None
        inner = getattr(value, "obj", None)
        return self.origin(inner) if inner is not None and inner is not value and data(inner) else None

    def adopt(self, value, node):
        if value is None or isinstance(value, PLAIN + SKIPPED):
            return
        try:
            ref = weakref.ref(value)
        except TypeError:
            if len(self.made) > KEPT:
                return
            ref = value
        self.made[id(value)] = (node, ref)

    def spread(self, values):
        for value in values:
            if isinstance(value, (list, tuple)):
                yield from value
            elif isinstance(value, dict):
                yield from value.values()
            else:
                yield value

    def inputs(self, values):
        found = []
        for value in self.spread(values):
            node = self.origin(value)
            node and node not in found and found.append(node)
        return found

    def control(self):
        path = os.path.join(self.output, CONTROL)
        while True:
            with contextlib.suppress(OSError):
                with open(path, encoding="utf-8") as handle:
                    word = handle.read().strip()
                os.remove(path)
                if word:
                    return word
            time.sleep(WAIT)

    def pause(self, node, values):
        shown = [v for v in self.spread(values) if data(v)][:4]
        self.emit({"paused": node, "inputs": [describe(self.origin(v) or kind(v), v) for v in shown]})
        word = self.control()
        self.stepping = word == "step"
        if word == "finish":
            self.breaks.clear()
        if word == "stop":
            raise Stopped()
        self.emit({"resumed": node})

    def record(self, node, role, inputs, out, elapsed, peak, error=None):
        known = self.nodes.get(node)
        if known is None:
            known = self.nodes[node] = {
                "node": node,
                "role": role,
                "calls": 0,
                "elapsed": 0.0,
                "peak": 0,
                "inputs": [],
                "output": describe(node, out) if out is not None else None,
            }
        known["calls"] += 1
        known["elapsed"] += elapsed
        known["peak"] = max(known["peak"], peak)
        known["inputs"].extend(i for i in inputs if i not in known["inputs"] and i != node)
        if error is not None:
            known["error"] = error
        if node not in self.touched:
            self.touched.append(node)
            self.emit(known)

    def observe(self, site, role, values, thunk, owner=None, user=False):
        seen = self.seen.get(site, 0)
        self.seen[site] = seen + 1
        if seen >= TRACKED:
            if site not in self.nodes:
                return thunk()
            started = time.perf_counter()
            result = thunk()
            self.nodes[site]["calls"] += 1
            self.nodes[site]["elapsed"] += time.perf_counter() - started
            return result
        inputs = self.inputs(values)
        flowing = bool(inputs) or user or any(data(v) for v in self.spread(values))
        if flowing and (self.stepping or site in self.breaks):
            self.pause(site, values)
        if flowing and site not in self.nodes:
            self.emit({"enter": site})
        base = self.begin()
        started = time.perf_counter()
        try:
            result = thunk()
        except Exception as error:
            elapsed, peak = time.perf_counter() - started, self.end(base)
            if id(error) not in self.blamed:
                self.blamed.add(id(error))
                self.record(site, role, inputs, None, elapsed, peak, {"name": type(error).__name__, "message": str(error)})
            raise
        elapsed, peak = time.perf_counter() - started, self.end(base)
        out = owner if result is None and data(owner) else result
        if not (flowing or data(out)):
            return result
        if role == "item":
            role = "filter" if data(values[1]) else "column"
        prior = self.origin(out) if user else None
        self.record(site, role, inputs, out, elapsed, peak)
        if prior and prior != site and prior not in inputs:
            self.nodes[site]["via"] = prior
        self.adopt(out, site)
        return result

    def call(self, site, fn, /, *args, **kwargs):
        owner = getattr(fn, "__self__", None) if isinstance(fn, METHODS) else None
        owner = None if isinstance(owner, types.ModuleType) else owner
        code = getattr(fn, "__code__", None) if isinstance(fn, (types.FunctionType, types.MethodType)) else None
        user = isinstance(code, types.CodeType) and code.co_filename in self.files
        values = [owner, *args, *kwargs.values()] if owner is not None else [*args, *kwargs.values()]
        return self.observe(site, "function" if user else "call", values, lambda: fn(*args, **kwargs), owner, user)

    def item(self, site, value, key):
        return self.observe(site, "item", [value, key], lambda: value[key])

    def operate(self, site, name, left, right):
        return self.observe(site, "operator", [left, right], lambda: getattr(operator, name)(left, right))

    def unary(self, site, name, value):
        return self.observe(site, "operator", [value], lambda: getattr(operator, name)(value))

    def store(self, site, value, target, key):
        def assign():
            target[key] = value

        before = self.origin(target)
        result = self.observe(site, "store", [target, value], assign, target)
        if site in self.nodes and before and before != site and before not in self.nodes[site]["inputs"]:
            self.nodes[site]["inputs"].insert(0, before)
        return result

    def source(self, name, value):
        node = f"in:{name}"
        self.nodes[node] = {
            "node": node,
            "role": "source",
            "calls": 0,
            "elapsed": 0.0,
            "peak": 0,
            "inputs": [],
            "output": describe(name, value),
        }
        self.emit(self.nodes[node])
        self.adopt(value, node)


def keys(seed, statements):
    last, found = {}, []
    for statement in statements:
        parts = [seed, statement["code"], *(f"{name}={last.get(name, seed)}" for name in statement["reads"])]
        key = hashlib.sha1("\0".join(parts).encode()).hexdigest()[:20]
        found.append(key)
        for name in statement["writes"]:
            last[name] = key
    return found


def keepable(scope, wanted):
    return {
        name: scope[name]
        for name in wanted
        if name in scope and not name.startswith("_") and not isinstance(scope[name], SKIPPED)
    }


def kept(cache, key, extension):
    return os.path.join(cache, f"{key}.{extension}")


def snapshot(cache, key, values, record):
    try:
        packed = pickle.dumps(values, protocol=pickle.HIGHEST_PROTOCOL)
    except Exception:
        return
    if len(packed) > SNAPSHOT:
        return
    with open(kept(cache, key, "pickle"), "wb") as handle:
        handle.write(packed)
    with open(kept(cache, key, "json"), "w", encoding="utf-8") as handle:
        json.dump(record, handle)


def restore(cache, key):
    try:
        with open(kept(cache, key, "json"), encoding="utf-8") as handle:
            record = json.load(handle)
        with open(kept(cache, key, "pickle"), "rb") as handle:
            return record, pickle.load(handle)
    except Exception:
        return None


def forget(cache, found):
    for key in found:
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


def ports(scope, wanted):
    return [{"name": name, "type": kind(scope[name])} for name in sorted(wanted) if name in scope and name != "show"]


def execute(flow, statement, tree, scope, out, err):
    before = {name: signature(value) for name, value in scope.items() if data(value)}
    known = {name: flow.origin(value) for name, value in scope.items() if not name.startswith("_")}
    flow.touched = []
    flow.emit({"statement": statement["index"], "running": True})
    measured = flow.memory
    if measured and statement["role"] != "step":
        tracemalloc.stop()
        flow.memory = False
    base = flow.begin()
    started = time.perf_counter()
    error = None
    with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
        try:
            exec(compile(ast.Module(body=[tree], type_ignores=[]), SOURCE, "exec"), scope)
        except Exception as raised:
            error = failure(raised)
    elapsed = time.perf_counter() - started
    peak = flow.end(base)
    if measured and not flow.memory:
        tracemalloc.start()
        flow.memory = True
    changed = {name for name, value in scope.items() if data(value) and before.get(name) != signature(value)}
    written = {
        name
        for name in (set(statement["writes"]) & set(scope)) | changed
        if not name.startswith("_") and name != "show" and not isinstance(scope[name], SKIPPED)
    }
    loose = [name for name in sorted(written) if flow.origin(scope[name]) in (None, known.get(name))]
    inputs = [known[name] for name in statement["reads"] if known.get(name)]
    tracked = [name for name in loose if inputs or not isinstance(scope[name], PLAIN)]
    if statement["role"] == "step" and (tracked or (inputs and not flow.touched) or (error and not flow.touched)):
        node = statement["node"]
        value = scope[tracked[0]] if tracked else None
        problem = error and {"name": error["name"], "message": error["message"]}
        flow.record(node, "statement", inputs, value, elapsed, peak, problem)
        for name in tracked:
            flow.adopt(scope[name], node)
    for node in flow.touched:
        flow.emit({**flow.nodes[node], "during": statement["index"]})
    return {
        "statement": statement["index"],
        "elapsed": elapsed,
        "memory": {"peak": peak} if base is not None else None,
        "writes": ports(scope, written),
        "made": {name: flow.origin(scope[name]) for name in written},
        "ok": error is None,
        "error": error,
    }, [flow.nodes[node] for node in flow.touched]


def charts(output, shown):
    listed = []
    for index, (title, html) in enumerate(shown):
        name = f"chart-{index}.html"
        with open(os.path.join(output, name), "w", encoding="utf-8") as handle:
            handle.write(html)
        listed.append({"title": title, "file": name})
    with open(os.path.join(output, "charts.json"), "w", encoding="utf-8") as handle:
        json.dump(listed, handle)


def trace(flow, code, scope, cache, seed, start, out, err):
    try:
        tree, found = plan(code)
    except SyntaxError as error:
        flow.emit({"plan": {"sections": [], "statements": [], "sites": []}})
        flow.emit({"statement": 0, "ok": False, "error": failure(error), "cached": False})
        return False
    flow.sites.extend(found["sites"])
    statements = found["statements"]
    found_keys = keys(seed, statements)
    start = len(statements) if start < 0 else start
    forget(cache, found_keys[start:])
    flow.emit({"plan": found})
    for name, value in list(scope.items()):
        if not name.startswith("_") and name != "show" and not isinstance(value, SKIPPED):
            flow.source(name, value)
    paused = {s["index"] for s in statements if flow.breaks & set(s["sites"])}
    anywhere = any(statements[index]["role"] != "step" for index in paused)
    for statement, body, key in zip(statements, tree.body, found_keys):
        held = anywhere or statement["index"] in paused
        cacheable = statement["role"] == "step" and bool(statement["writes"]) and not held
        saved = restore(cache, key) if cacheable else None
        if saved is not None:
            (record, nodes), values = saved
            scope.update(values)
            for node in nodes:
                flow.nodes[node["node"]] = node
                flow.emit({**node, "cached": True, "during": statement["index"]})
            for name, node in record["made"].items():
                name in scope and node and flow.adopt(scope[name], node)
            flow.emit({**record, "statement": statement["index"], "cached": True})
            continue
        record, nodes = execute(flow, statement, body, scope, out, err)
        flow.emit({**record, "cached": False})
        if not record["ok"]:
            return False
        if cacheable:
            snapshot(cache, key, keepable(scope, record["made"]), [record, nodes])
    return True


def settings(raw):
    with contextlib.suppress(Exception):
        return json.loads(raw)
    return {}


def main():
    if len(sys.argv) == 3 and sys.argv[2] == "--plan":
        code = open(sys.argv[1], encoding="utf-8").read()
        try:
            found = plan(code)[1]
        except SyntaxError as error:
            found = {"sections": [], "statements": [], "sites": [], "error": failure(error)}
        sys.stdout.write(json.dumps(found))
        return
    source, table_file, output, cache, seed, start = sys.argv[1:7]
    chosen = settings(sys.argv[7] if len(sys.argv) > 7 else "{}")
    os.makedirs(cache, exist_ok=True)
    shown = []
    code = open(source, encoding="utf-8").read()
    scope = {
        "__name__": "__main__",
        "table_path": table_file,
        "rows": load(table_file),
        "show": lambda chart, title=None: shown.append((title or f"Chart {len(shown) + 1}", markup(chart))),
    }
    if "df" in code and os.path.getsize(table_file):
        scope["df"] = frame(table_file)
    out, err = io.StringIO(), io.StringIO()
    ok = False
    with open(os.path.join(output, "steps.jsonl"), "w", encoding="utf-8") as handle:
        flow = Flow(handle, output, chosen.get("breaks", []), chosen.get("memory", True))
        sys.path.insert(0, os.getcwd())
        sys.meta_path.insert(0, Finder(flow, os.getcwd()))
        flow.memory and tracemalloc.start()
        try:
            scope[HOOK] = flow
            ok = trace(flow, code, scope, cache, seed, int(start), out, err)
        except Stopped:
            flow.emit({"stopped": True})
    tracemalloc.is_tracing() and tracemalloc.stop()
    sys.stdout.write(out.getvalue())
    sys.stderr.write(err.getvalue())
    charts(output, shown)
    sys.exit(0 if ok else 1)


main()
