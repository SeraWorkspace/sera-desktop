# Plugins

[Feature guide](../FEATURES.md) › Plugins

A plugin is a small folder that adds file formats, script verbs, output formats and commands to Sera Desktop. Plugins use the same registries as the app itself and run in the same sandbox as [scripts](scripts.md).

![Browsing the community catalog, picking Example source and installing it, which opens it in the Installed tab](../gifs/plugins.gif)

![The plugin manager: installed plugins on the left with their state, the selected plugin's permissions, settings, error console and origin on the right](../screenshots/features/18-plugins.png)

## What you can do

| A plugin can add | Written as | Shows up as |
| --- | --- | --- |
| **Sources**: new file formats to open | `fn read(text)` returning `table_of(names, rows)` | A new extension in the open dialog and drag and drop |
| **Transforms**: new script verbs | `fn zscore(name)` changing `this` | `table.zscore("Sales")` in scripts, listed in the editor's reference |
| **Exporters**: new output formats | `fn markdown(table)` returning the file's text | A format for `table.save` and *Export data…* |
| **Commands** | Any function | An entry in the palette and the *Data* menu that adds a step to the current file's pipeline, so it is reproducible and can be switched off |

## How to

1. Open *View › Plugins…*, or *View › Browse plugins…* to start from the community catalog.
2. Install a plugin: pick one in the *Browse* tab and press *Install*, or paste a folder, a `.seraplugin` archive, a web address ending in `.seraplugin` or a git repository address and press *Install*, or pick one with *Folder…* or *Archive…*.
3. Approve the permissions it asks for, or choose *Not now* to keep it in its sandbox.
4. Use it: its file formats, script verbs and commands are there at once, without restarting.

A plugin is a folder holding a `plugin.json` that lists what it adds and a `main.rhai` with the functions. Folders dropped by hand into the `plugins` folder next to your settings load too: press *Reload all* after changing one.

## The plugin manager

| Action | What it does |
| --- | --- |
| **Install** | Checks the manifest and the code before anything is copied, then places the plugin in the `plugins` folder under its id. Installing a plugin that is already there replaces it and keeps its permissions and settings. |
| **On / Off** | Turns a plugin off without removing it: its formats, verbs, commands and menu entries leave at once and come back when it is turned on. |
| **Update** | Installs the plugin again from where it came from: the same folder, archive, web address or repository. |
| **Uninstall** | Click twice: removes the folder, the permissions and the settings. |
| **Reload all** | Reads every plugin folder again, for plugins edited by hand. |
| **Safe mode** | Turns every plugin off until it is switched off again, to rule plugins out when something goes wrong. Starting Sera Desktop with `SERA_DESKTOP_SAFE_MODE=1` does the same for one run. |
| **Developer mode** | Installs plugins that came from a folder again as soon as a file in that folder changes, and lists every call of a plugin with its time in the error console. |

Each plugin shows a dot in the list: green when on, orange when it has recorded errors, hollow when off, red when it did not load. The **error console** lists the last errors of the plugin's functions with the time, the function and the line in `main.rhai`; a plugin that did not load shows the file, line and field at fault.

[docs/plugins/pipe-tables](../plugins/pipe-tables) is a complete example: it opens `.pipes` files with a configurable delimiter, adds a `zscore` verb, saves Markdown tables and adds a command that lowercases every text column.

## The community catalog

The *Browse* tab lists the plugins people share. Search by name, author or keyword, filter by category, and open a plugin to read its description, screenshots, the permissions it will ask for and its checksum.

![The Browse tab of the plugin manager: catalog plugins on the left with their state, the selected plugin's description, permissions and checksum on the right](../screenshots/features/47-plugin-catalog.png)

| In the list | Means |
| --- | --- |
| Hollow dot | Not installed: *Install* |
| Gold dot | A newer version is listed: *Update* |
| Green dot | The listed version is installed |
| Red dot | Needs a newer plugin API than this Sera Desktop has |

*Install* downloads the archive and refuses it unless its sha256 is the one the catalog lists, its `plugin.json` has the listed id and version, and it asks for no permission the catalog does not show. Only then is it checked and placed like any other plugin, with its permissions asked one by one. A plugin installed from the catalog updates from the catalog: *Update* in the *Installed* tab takes the version listed there.

The catalog is an `index.json` read from the sera-desktop repository and kept for ten minutes; *Refresh* reads it again. The address at the bottom of the tab can point to another catalog, on the web or in a folder, for a team mirror or an offline copy: archives and pictures are read next to its `index.json`. *Default* goes back to the community catalog.

To list your own plugin, see [Share a plugin in the catalog](../plugins/share-in-the-catalog.md).

## Write your own

**[Write your first plugin](../plugins/write-your-first-plugin.md)** walks through it in ten minutes with the developer kit:

| Command | Does |
| --- | --- |
| `sera-desktop plugin new <name> --kind <kind>` | Writes a working plugin with its tests, one kind per extension point |
| `sera-desktop plugin check [folder]` | Validates the manifest and the code and runs the tests in `tests.rhai` |
| `sera-desktop plugin pack [folder]` | Builds the `.seraplugin` archive and prints its sha256 and its catalog entry |
| `sera-desktop plugin index [index.json]` | Validates a catalog index and checks every archive stored next to it |

[docs/plugins/examples](../plugins/examples) holds one example per extension point, each written by `plugin new` and passing its tests.

## Python plugins

A plugin can be written in Python instead of Rhai: put a `main.py` next to `plugin.json` in place of `main.rhai`, and ask for the `python` capability. Every function receives and returns a pandas `DataFrame`, or a polars one when `environment.frame` is `polars`:

| Entry | Function | Returns |
| --- | --- | --- |
| `sources` | `read(text)` | A data frame |
| `transforms`, `commands` | `verb(frame, *args)` | The changed data frame |
| `exporters` | `write(frame)` | The file's text |

```json
{
  "id": "zscore",
  "name": "Z-score",
  "version": "1.0.0",
  "api": "^2",
  "capabilities": ["python"],
  "environment": { "frame": "pandas", "packages": ["pandas>=2", "scipy"] },
  "transforms": [{ "function": "zscore", "title": "table.zscore(\"column\")" }]
}
```

```python
import pandas as pd


def zscore(frame: pd.DataFrame, name: str) -> pd.DataFrame:
    column = frame[name]
    frame[name] = (column - column.mean()) / column.std(ddof=0)
    return frame
```

The plugin runs with the Python interpreter chosen in the notebook settings. Allowing its `python` permission installs the `environment.packages` into that interpreter first, and the switch says which packages it will install. Until the permission is granted, its verbs fail with a message naming it. An exception is reported with its message and the line of `main.py` it came from. `sera-desktop plugin new <name> --kind python` writes one.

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
| `sources`, `transforms`, `exporters`, `commands` | What the plugin adds, each entry naming a `function` of `main.rhai` or `main.py`, with an optional `title` and `description`. Sources and exporters also give their `extension` or `extensions`. |
| `contributes` | Entries for the app's extension points, see below. |
| `environment` | For Python plugins, the data frame library (`pandas` or `polars`) and the `packages` to install, as pip requirements. |

### Extension points

`contributes` adds entries to the app's own registries, next to the built-in ones. Each key is an extension point; a plugin turned off takes its entries with it.

| Point | Each entry | Shows up as |
| --- | --- | --- |
| `columnActions` | `title`, `transform` (one of the plugin's `transforms`), optional `kinds` among `numeric`, `categorical`, `date`, `empty` | An entry of the column menu that adds the step `table.<transform>("<column>")` to the pipeline |
| `snippets` | `title`, `code`, optional `kind` (`code` or `markdown`) and `description` | A *Notebook* command that inserts the cell after the current one |
| `presets` | `title`, `family`, optional `variant`, `params` and `methods`, each method a SeraPlot chart method `name` with its `args` | A *Chart* command that applies the family, variant, parameters and chart methods to the current chart, keeping its columns |
| `themes` | `name`, `values` like a saved theme, optional `kind` (`theme` or `app`) | A theme in the theme studio's list, marked with the plugin's name |
| `detectors` | `title`, `function` (a Rhai function that takes the table), optional `description` | A detector of the [Insights](insights.md) view, whose findings are ranked with the built-in ones |
| `analyses` | `title`, `function` (a Rhai function that takes the table and a map of the chosen columns), `roles` (the column roles it asks for), optional `description` | A template of [Analysis templates](analysis-templates.md); the function returns `#{ table, summary, chart: #{ family, variant, kwargs } }` |

```json
"contributes": {
  "columnActions": [{ "title": "Standardize as z-scores", "transform": "zscore", "kinds": ["numeric"] }],
  "snippets": [{ "title": "Read a .pipes file with pandas", "code": "import pandas as pd\n\nframe = pd.read_csv(\"data.pipes\", sep=\"|\")" }],
  "presets": [{ "title": "Bars with value labels", "family": "bar", "methods": [{ "name": "value_labels" }] }],
  "themes": [{ "name": "Pipe ink", "values": { "palette": ["#8a6114", "#3f5e8c"], "font": "Georgia" } }]
}
```

An unknown point, a missing field or a column action naming a function that is not one of the plugin's transforms is reported with the line and the field, like the rest of the manifest. A preset whose chart method is not in the installed SeraPlot applies without it and says which one it skipped. The *Extends* section of the plugin manager lists what each plugin contributes.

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

- Installing from a git repository needs `git` on the `PATH`.
- A catalog `index.json` from a newer Sera Desktop is refused with a message asking to update the app, rather than read wrongly. Archives are zip files with `plugin.json` at their root or in a single folder, up to 64 MB unpacked.

- Without capabilities, plugins have no access to files, the network or other programs: like scripts, they only see the table they are given.
- Each plugin runs in its own scope: script steps only see the transforms and commands it lists, never its helper functions, and two plugins can use the same helper names.
- An error inside a plugin's verb is reported on the script line that called it, with the plugin's name and its own line.

## See also

- [Write your first plugin](../plugins/write-your-first-plugin.md)
- [Share a plugin in the catalog](../plugins/share-in-the-catalog.md)
- [Scripts and pipelines](scripts.md)
- [Opening data](opening-data.md)
