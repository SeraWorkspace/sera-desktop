import importlib.util
import io
import json
import os
import sys


def load(path, frame):
    if frame == "polars":
        import polars

        return polars.read_csv(path)
    import pandas

    return pandas.read_csv(path)


def table(result, path):
    if hasattr(result, "write_csv"):
        result.write_csv(path)
        return True
    if hasattr(result, "to_csv"):
        result.to_csv(path, index=False)
        return True
    return False


def main():
    folder, function, mode, given, arguments, output, frame = sys.argv[1:8]
    sys.path.insert(0, folder)
    spec = importlib.util.spec_from_file_location("plugin_main", os.path.join(folder, "main.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    run = getattr(module, function, None)
    if run is None:
        raise SystemExit(f"main.py has no function {function}")
    if mode == "read":
        with open(given, encoding="utf-8") as handle:
            result = run(handle.read())
    elif mode == "export":
        result = run(load(given, frame))
    else:
        with open(arguments, encoding="utf-8") as handle:
            result = run(load(given, frame), *json.load(handle))
    if mode == "export":
        with io.open(os.path.join(output, "result.txt"), "w", encoding="utf-8", newline="") as handle:
            handle.write("" if result is None else str(result))
        return
    if not table(result, os.path.join(output, "result.csv")):
        raise SystemExit(f"{function} must return a data frame, it returned {type(result).__name__}")


main()
