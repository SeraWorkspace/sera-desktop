# Share a plugin in the catalog

[Feature guide](../FEATURES.md) › [Plugins](../features/plugins.md) › Share a plugin in the catalog

The community catalog is an `index.json` in a public SeraWorkspace repository, with the plugin archives stored next to it. Sera Desktop reads it in the *Browse* tab of the plugin manager. Adding your plugin is one pull request.

## 1. Pack it

```sh
sera-desktop plugin pack unit-tools
```

```
Unit tools 1.0.0 (unit-tools)
ok  test_doubles_every_value  0.4 ms
1 passed
packed unit-tools-1.0.0.seraplugin (1.2 KiB)
sha256 9c1f…
catalog entry: "id": "unit-tools", "version": "1.0.0", "download": "archives/unit-tools-1.0.0.seraplugin", "sha256": "9c1f…"
```

`pack` runs the plugin's tests first and refuses to pack a plugin whose tests fail. The archive holds the same bytes every time for the same files, so anyone can pack your folder again and get the same sha256.

## 2. Add your entry

Fork the catalog repository, copy the archive into `archives/` and add an entry to the `plugins` list of `index.json`:

```json
{
  "id": "unit-tools",
  "name": "Unit tools",
  "version": "1.0.0",
  "api": "^2",
  "description": "Converts between metric and imperial units.",
  "author": "Ada Lovelace",
  "license": "MIT",
  "homepage": "https://github.com/ada/unit-tools",
  "category": "Cleaning",
  "keywords": ["units", "conversion"],
  "capabilities": [],
  "icon": "icons/unit-tools.svg",
  "screenshots": ["screenshots/unit-tools.png"],
  "download": "archives/unit-tools-1.0.0.seraplugin",
  "sha256": "9c1f…"
}
```

| Field | Rule |
| --- | --- |
| `id`, `name`, `version` | The same as in the plugin's `plugin.json`. `version` is `1.0.0` style. |
| `api` | The plugin API range, as in `plugin.json`. Listings for a newer API show as *Needs a newer Sera Desktop*. |
| `capabilities` | Every permission the plugin asks for. An archive asking for one that is not listed is refused at install. |
| `download` | A path next to `index.json`, or an `https` address, ending in `.seraplugin`. |
| `sha256` | The 64 hexadecimal digits printed by `plugin pack`. |
| `icon`, `screenshots` | Optional, paths next to `index.json` or `https` addresses. Screenshots show at 16:10. |
| `description`, `author`, `license`, `homepage`, `category`, `keywords` | Shown in the catalog and searched. Use an existing category when one fits. |

The file starts with `"format": 1`. Each id appears once: to publish a new version, change the entry's `version`, `download` and `sha256` and add the new archive.

## 3. Check it and open the pull request

```sh
sera-desktop plugin index index.json
```

```
  ok  pipe-tables   1.1.0  0 tests passed
  ok  unit-tools    1.0.0  1 tests passed
2 plugins listed, 0 failed
```

`plugin index` validates every entry, then for each archive stored next to the index checks its sha256, unpacks it, checks that its `plugin.json` agrees with the entry and runs its tests. The catalog repository runs the same command on every pull request ([validate.yml](catalog/validate.yml)), so a pull request that passes it locally passes there.

You can try your entry in the app before opening the pull request: in the *Browse* tab, set the catalog address at the bottom to your local `index.json` and press *Use*.

## The starting catalog

[catalog](catalog) holds the first `index.json`, with [Pipe tables](pipe-tables) and the four [examples](examples), and the workflow that validates it. It is the content the community catalog repository starts from.
