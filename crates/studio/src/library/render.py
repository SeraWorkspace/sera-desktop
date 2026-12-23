import json
import sys
import traceback

import seraplot as sp

CHANNEL = sys.stdout
sys.stdout = sys.stderr


def markup(chart):
    html = getattr(chart, "html", None)
    if isinstance(html, str):
        return html
    if hasattr(chart, "_repr_html_"):
        return chart._repr_html_()
    return str(chart)


def draw(request):
    chart = getattr(sp, request["family"])(**request.get("kwargs", {}))
    for call in request.get("methods", []):
        chart = getattr(chart, call["name"])(**call.get("args", {})) or chart
    return markup(chart)


def answer(reply):
    CHANNEL.write(json.dumps(reply) + "\n")
    CHANNEL.flush()


answer({"ready": getattr(sp, "__version__", "")})
for line in sys.stdin:
    if not line.strip():
        continue
    try:
        answer({"html": draw(json.loads(line))})
    except Exception as error:
        answer({"error": f"{type(error).__name__}: {error}", "trace": traceback.format_exc(limit=3)})
