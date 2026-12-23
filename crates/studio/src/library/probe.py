import json
import os
import sys
import sysconfig


def host():
    return {
        "python": "%d.%d" % sys.version_info[:2],
        "platform": sysconfig.get_platform(),
        "executable": sys.executable,
    }


def emit(text):
    sys.stdout.buffer.write(text.encode("utf-8"))
    sys.stdout.flush()


try:
    import seraplot as sp
except Exception as error:
    emit(json.dumps({"missing": repr(error), "host": host()}))
    raise SystemExit(0)


def native(name, *args, fallback="null"):
    function = getattr(sp, name, None)
    if function is None:
        return fallback
    try:
        found = function(*args)
    except Exception:
        return fallback
    return fallback if found is None else found


def loaded(name, *args, fallback=None):
    try:
        return json.loads(native(name, *args))
    except Exception:
        return fallback


def public(name):
    function = getattr(sp, name, None)
    try:
        found = function() if function else None
    except Exception:
        return None
    return found if isinstance(found, (dict, list)) else None


families = loaded("_chart_variants_json") or public("chart_variants") or {}
flat_demos = loaded("_params_json") or public("params") or {}
flat_required = loaded("_true_required_params_json") or public("true_required_params") or {}


def each(pick):
    return {
        family: {variant["key"]: pick(family, variant["key"]) for variant in entry.get("variants", [])}
        for family, entry in families.items()
    }


def demo(family, variant):
    code = native("demo", family, variant, fallback="")
    return code or (flat_demos.get(family) or {}).get(variant) or ""


def required(family, variant):
    named = loaded("_true_required_params_json", family, variant)
    if isinstance(named, list):
        return named
    return (flat_required.get(family) or {}).get(variant) or []


chart = getattr(sp, "Chart", None)
members = [name for name in dir(chart) if chart and not name.startswith("_") and callable(getattr(chart, name, None))]
methods = loaded("_chart_methods_json", fallback=[]) or members
signatures = {}
for name in methods:
    text = getattr(getattr(chart, name, None), "__text_signature__", None)
    if text:
        signatures[name] = text

parts = [
    ("version", json.dumps(str(getattr(sp, "__version__", "")))),
    ("package", json.dumps(os.path.dirname(os.path.abspath(sp.__file__)))),
    ("host", json.dumps(host())),
    ("families", json.dumps(families)),
    ("demos", json.dumps(each(demo))),
    ("required", json.dumps(each(required))),
    ("docs", native("_docs_json", fallback="[]")),
    ("methods", json.dumps(methods)),
    ("signatures", json.dumps(signatures)),
    ("regions", native("_map_regions_json", fallback="{}")),
]
emit("{" + ",".join('"%s":%s' % (key, value) for key, value in parts) + "}")
