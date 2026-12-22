# Plugins

[Feature guide](../FEATURES.md) › Plugins

A plugin is a small folder that adds file formats, script verbs, output formats and commands to Sera Desktop. Plugins use the same registries as the app itself and run in the same sandbox as [scripts](scripts.md).

![The plugins dialog listing an installed plugin with what it adds, and a broken one with its error line](../screenshots/features/18-plugins.png)

## What you can do

| A plugin can add | Written as | Shows up as |
| --- | --- | --- |
| **Sources**: new file formats to open | `fn read(text)` returning `table_of(names, rows)` | A new extension in the open dialog and drag and drop |
| **Transforms**: new script verbs | `fn zscore(name)` changing `this` | `table.zscore("Sales")` in scripts, listed in the editor's reference |
| **Exporters**: new output formats | `fn markdown(table)` returning the file's text | A format for `table.save` and *Export data…* |
| **Commands** | Any function | An entry in the palette and the *Data* menu that adds a step to the current file's pipeline, so it is reproducible and can be switched off |

## How to

1. Create a folder in the `plugins` folder next to your settings.
2. Add a `plugin.json` that lists what the plugin adds, and a `main.rhai` with the functions.
3. Restart Sera Desktop: plugins load at start.
4. Open *View › Plugins…* to see what each plugin adds, and why a broken one did not load, with its line.

[docs/plugins/pipe-tables](../plugins/pipe-tables) is a complete example: it opens `.pipes` files, adds a `zscore` verb, saves Markdown tables and adds a command that lowercases every text column.

## Good to know

Plugins have no access to files, the network or other programs: like scripts, they only see the table they are given.

## See also

- [Scripts and pipelines](scripts.md)
- [Opening data](opening-data.md)
