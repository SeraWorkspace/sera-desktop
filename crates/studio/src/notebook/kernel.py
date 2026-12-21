import ast
import base64
import contextlib
import io
import json
import os
import sys
import time
import traceback

CELL = "<cell>"
channel = sys.stdout
scope = {"__name__": "__main__"}
displayed = []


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


def stream(name, text):
    return [{"output_type": "stream", "name": name, "text": text}] if text else []


def run(code, count):
    displayed.clear()
    out, err = io.StringIO(), io.StringIO()
    result, error = None, None
    started = time.perf_counter()
    try:
        tree = ast.parse(code, CELL, "exec")
        last = tree.body.pop() if tree.body and isinstance(tree.body[-1], ast.Expr) else None
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            exec(compile(tree, CELL, "exec"), scope)
            value = eval(compile(ast.Expression(last.value), CELL, "eval"), scope) if last else None
            figures()
        if value is not None and not code.rstrip().endswith(";"):
            scope["_"] = value
            result = {"output_type": "execute_result", "execution_count": count, "data": bundle(value), "metadata": {}}
    except KeyboardInterrupt as interrupted:
        error = failure(interrupted)
    except BaseException as raised:
        error = failure(raised)
    outputs = stream("stdout", out.getvalue()) + list(displayed) + ([result] if result else []) + stream("stderr", err.getvalue()) + ([error] if error else [])
    return {"count": count, "outputs": outputs, "elapsed": time.perf_counter() - started, "ok": error is None}


def main():
    os.environ.setdefault("MPLBACKEND", "Agg")
    scope["display"] = display
    sys.stdin.reconfigure(encoding="utf-8")
    count = 0
    for line in sys.stdin:
        request = json.loads(line)
        count += 1
        reply = run(request["code"], count)
        reply["id"] = request["id"]
        channel.write(json.dumps(reply) + "\n")
        channel.flush()


main()
