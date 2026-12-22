# Write your first plugin

[Feature guide](../FEATURES.md) › [Plugins](../features/plugins.md) › Write your first plugin

This guide takes about ten minutes. You will write a plugin that adds a script verb, test it, use it in the app while you edit it, and pack it to share.

![The plugin manager in developer mode, with the calls of a plugin and their time](../screenshots/features/46-plugin-developer.png)

## 1. Scaffold it

The `sera-desktop` command line writes a working plugin with its tests:

```sh
sera-desktop plugin new "Unit tools" --kind transform
```

```
wrote unit-tools in ./unit-tools
Unit tools 0.1.0 (unit-tools)
ok  test_doubles_every_value  0.4 ms
1 passed
```

`sera-desktop plugin kinds` lists every kind `new` can write, each one a starting point for one extension point:

| Kind | Adds | Example |
| --- | --- | --- |
| `source` | A file format to open, `fn read(text)` returning `table_of(names, rows)` | [examples/source](examples/source) |
| `transform` | A script verb, `fn double(name)` changing `this` | [examples/transform](examples/transform) |
| `exporter` | A file format to save, `fn write(table)` returning the file's text | [examples/exporter](examples/exporter) |
| `command` | A palette and *Data* menu entry that adds a pipeline step | [examples/command](examples/command) |

[pipe-tables](pipe-tables) puts the four together with a setting and an icon.

The folder holds three files:

| File | Holds |
| --- | --- |
| `plugin.json` | The [manifest](../features/plugins.md#the-manifest): id, name, version, the API range and what the plugin adds |
| `main.rhai` | The functions, in the same language as [scripts](../features/scripts.md) |
| `tests.rhai` | Tests: every function whose name starts with `test_` |

## 2. Write it

Change the verb in `main.rhai` so it converts miles to kilometres:

```rust
fn km(name) {
    this.map(name, |v| v * 1.609344);
}
```

and its entry in `plugin.json`:

```json
"transforms": [{ "function": "km", "title": "table.km(\"column\")", "description": "Converts a column of miles to kilometres" }]
```

## 3. Test it

A test builds a small table with `table_of`, calls the plugin's functions and checks the result with `expect(condition, message)`:

```rust
fn test_converts_miles() {
    let table = table_of(["distance"], [[10.0]]);
    table.km("distance");
    expect(table.column("distance")[0] > 16.09, "10 miles is about 16.09 km");
}
```

```sh
sera-desktop plugin check unit-tools
```

`check` reads the manifest, compiles the code and runs every test with the capabilities the plugin asks for. A failure names the file and line, in `main.rhai` or `tests.rhai`, and the command exits with an error so it can run in CI.

## 4. Use it while you edit it

1. Open *View › Plugins…*, press *Folder…* and pick the `unit-tools` folder.
2. Switch on **Developer mode** in the plugin manager.
3. Edit `main.rhai` and save: the plugin is installed again from its folder within a second, without restarting, and a toast says so. When the new code does not compile, the toast gives the file and line and the previous version stays loaded.
4. The plugin's **Error console** lists each call with its function, its time in milliseconds and its result, so you can see which verb is slow or failing.

## 5. Pack it and share it

```sh
sera-desktop plugin pack unit-tools
```

```
packed unit-tools-0.1.0.seraplugin (1.2 KiB)
sha256 4f1c…
```

`pack` runs `check` first and refuses a plugin whose tests fail. The `.seraplugin` file is a zip archive: anyone can install it with *Archive…* or by pasting its web address in the plugin manager. Publish the sha256 next to it so people can verify the download.

## Reference

| Command | Does |
| --- | --- |
| `sera-desktop plugin new <name> [--kind <kind>] [--in <folder>]` | Writes a plugin, then runs its tests |
| `sera-desktop plugin check [folder]` | Validates the manifest and the code and runs `tests.rhai` |
| `sera-desktop plugin pack [folder] [--out <file>]` | Checks, then writes the `.seraplugin` archive and prints its sha256 |
| `sera-desktop plugin kinds` | Lists the kinds of plugin `new` can write |

Inside `main.rhai` a plugin has every [script verb](../features/scripts.md), `table_of(names, rows)`, `setting("key")` for its [settings](../features/plugins.md#settings), and the functions of the [capabilities](../features/plugins.md#capabilities) it was granted.
