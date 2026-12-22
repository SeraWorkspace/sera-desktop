# Plugins

[Feature guide](../FEATURES.md) › Plugins

A plugin is a small folder that adds file formats, script verbs, output formats and commands to Sera Desktop. Plugins use the same registries as the app itself and run in the same sandbox as [scripts](scripts.md).

![The plugins dialog listing a plugin with its icon, author and settings, another one asking for permissions, and a broken one with the file, line and field at fault](../screenshots/features/18-plugins.png)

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
4. Open *View › Plugins…* to see what each plugin adds, its permissions and settings, and why a broken one did not load, with the file, line and field at fault.

[docs/plugins/pipe-tables](../plugins/pipe-tables) is a complete example: it opens `.pipes` files with a configurable delimiter, adds a `zscore` verb, saves Markdown tables and adds a command that lowercases every text column.

## The manifest

`plugin.json` describes the plugin. Only `name` is required; a manifest without `api` is read as a first-version plugin and keeps loading unchanged.

```json
{
  "id": "pipe-tables",
  "name": "Pipe tables",
  "version": "1.1.0",
  "api": "^2",
  "description": "Opens and saves pipe separated text.",
  "author": "Ada Lovelace",
  "homepage": "https://github.com/ada/pipe-tables",
  "license": "MIT",
  "icon": "icon.svg",
  "category": "Formats",
  "keywords": ["pipes", "markdown"],
  "capabilities": ["files"],
  "requires": { "unit-tools": "^1.2" },
  "settings": [
    { "key": "delimiter", "title": "Delimiter", "type": "text", "default": "|" }
  ],
  "sources": [{ "extensions": ["pipes"], "function": "read" }]
}
```

| Field | What it means |
| --- | --- |
| `id` | Lowercase letters, digits and `-`. Names the plugin's commands (`plugin.<id>.<function>`), its settings and its dependencies. Defaults to the name in lowercase. |
| `version` | The plugin's own version, `1.0.0` style. Required once `api` is set. |
| `api` | The plugin API versions the plugin works with, as a range: `^2`, `>=2.0, <3`. The app has plugin API **2.0.0**; a plugin asking for another one is not loaded and says which version it needs. |
| `author`, `homepage`, `license`, `icon`, `category`, `keywords` | Shown in the plugins view. `icon` is a file inside the plugin folder. |
| `capabilities` | What the plugin asks to do beyond the sandbox, see below. |
| `requires` | Other plugins this one needs, by id, with a version range. They load first; when one is missing or too old the plugin is not loaded and says which. |
| `settings` | Values the user can change, see below. |
| `sources`, `transforms`, `exporters`, `commands` | What the plugin adds, each entry naming a `function` of `main.rhai`, with an optional `title` and `description`. Sources and exporters also give their `extension` or `extensions`. |

### Capabilities

Nothing is granted by default: a plugin that lists a capability only gets it once the user approves it, and the approval can be taken back at any time. In *View › Plugins…* each permission the plugin asks for is a switch: click it to grant it, click it again to take it back. The change applies at once, without restarting.

| Capability | Grants |
| --- | --- |
| `files` | `read_text(path)` and `list_files(folder)` |
| `network` | `fetch(url)`, the text at an http or https address |
| `python` | Running Python with the notebook kernel's interpreter |
| `panels` | Adding its own panels to the workspace |

Calling one of these functions without the capability fails with a message naming the permission, in plugins and in scripts alike.

### Settings

Each setting has a `key`, a `type` and an optional `title`, `description` and `default`. The plugins view draws a form from them, and the plugin reads the current value with `setting("key")`. *Save settings* checks every value against its type and applies them at once; a value out of range is refused with the setting's name.

| Type | Value | Extra fields |
| --- | --- | --- |
| `number` | A number | `min`, `max` |
| `bool` | `true` or `false` | |
| `text` | A line of text | |
| `enum` | One of the options | `options`, a list of texts |
| `color` | `#rrggbb` | |

A default that does not fit its type, an unknown type or two settings with the same key are reported with the line and the field, for example `plugin.json line 13, settings[1].type: no setting type named slider, use bool, color, enum, number, text`.

## Good to know

- Without capabilities, plugins have no access to files, the network or other programs: like scripts, they only see the table they are given.
- Each plugin runs in its own scope: script steps only see the transforms and commands it lists, never its helper functions, and two plugins can use the same helper names.
- An error inside a plugin's verb is reported on the script line that called it, with the plugin's name and its own line.

## See also

- [Scripts and pipelines](scripts.md)
- [Opening data](opening-data.md)
