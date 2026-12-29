import contextlib
import io
import json
import sys
import traceback

with open(sys.argv[1], encoding="utf-8") as handle:
    cells = json.load(handle)

captured = []
scope = {"__name__": "__main__"}


def finish(code):
    if len(sys.argv) > 2:
        with open(sys.argv[2], "w", encoding="utf-8") as handle:
            json.dump(captured, handle)

    sys.exit(code)


for index, code in enumerate(cells, start=1):
    printed = io.StringIO()

    try:
        with contextlib.redirect_stdout(printed):
            exec(compile(code, f"cell {index}", "exec"), scope)
    except SystemExit as stop:
        captured.append({"code": code, "output": printed.getvalue()})
        sys.stdout.write(printed.getvalue())

        if stop.code not in (None, 0):
            print(f"cell {index} stopped the notebook: {stop.code}", file=sys.stderr)
            finish(1)

        finish(0)
    except Exception as error:
        captured.append({"code": code, "output": printed.getvalue(), "error": str(error)})
        sys.stdout.write(printed.getvalue())
        traceback.print_exc()
        print(f"cell {index}: {type(error).__name__}: {error}", file=sys.stderr)
        finish(1)

    captured.append({"code": code, "output": printed.getvalue()})
    sys.stdout.write(printed.getvalue())

finish(0)
