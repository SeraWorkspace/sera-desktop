# Publish and embed

[Feature guide](../FEATURES.md) › Publish and embed

Share charts with people who do not have Sera Desktop: publish them as one HTML file or as a small site, and paste them into docs, wikis and notebooks. The charts stay SeraPlot's own interactive charts, and the published pages open offline in any browser.

![Publishing two chart tabs as a site folder, checking the size against the budget and copying an embed snippet](../gifs/publish.gif)

![The Publish dialog with every chart tab as a site folder, the size of each part drawn by SeraPlot against the budget, and the embed snippets](../screenshots/features/92-publish.png)

## What you can do

- Publish the current chart, every chart tab or the charts pinned to the dashboard, with the dashboard filters that are on.
- Get one self-contained HTML file to send, or a site folder to put on any web server.
- See the size of what you publish against a budget before anything is written.
- Let a published site refresh its charts from a URL, and still show its snapshot offline.
- Copy an HTML, Markdown or notebook snippet that embeds each chart.

## How to

1. Choose **File › Publish…**, or press <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>U</kbd>.
2. Under **What**, pick this chart, every chart tab or the dashboard charts. Each choice shows how many charts it holds.
3. Under **As**, pick **One HTML file** or **A site folder**, and give the page a name.
4. Check the size, then click **Publish** and choose where to save the file or the folder.
5. Copy the snippets you need from the **Embed** list.

### One HTML file

Every chart is drawn inside the one page, each in its own frame, with its title underneath. The file holds its charts and their data, so it opens offline, by double-click or from an email attachment.

### A site folder

| File | Holds |
| --- | --- |
| `index.html` | every chart, with a link to its own page |
| `charts/<name>.html` | one chart on a page of its own, the page an `<iframe>` embeds |
| `charts/<name>.svg` | the same chart as a still SVG picture, for Markdown and README files |
| `data.json` | each chart's type, data and chart methods, by name |
| `embed.html` | the embed snippets of every chart |
| `style.css` | the look of the pages |

Each chart gets a short name from its title, such as `revenue-by-region`. Put the folder on any static web host, or open `index.html` directly.

When the folder you choose already holds files with the same names, nothing is written: the dialog names them, and you replace them or choose another folder. Files with other names are left as they are. A site published by Sera Desktop is updated without a question.

![The published site opened in a browser, with its two SeraPlot charts and their titles](../screenshots/features/93-publish-site.png)

### Data

**A snapshot in the pages** keeps the data as it was when you published. For a site, **Refresh from a URL** makes every chart page read `data.json` from the address you give each time it opens, and redraw its chart with the SeraPlot engine bundled in the site. Publish the site once, then put an updated `data.json` at that address to refresh every reader. When the address cannot be read, the page keeps its snapshot and says so in a corner; hover the note to see why.

### Size budget

The dialog measures what it is about to write and draws the size of the pages, the images, the data and the engine against the budget of the format: 10 MB for one HTML file and 40 MB for a site folder. A site that refreshes from a URL carries the SeraPlot engine, which is most of its size. Over the budget, the dialog says so and you can still publish.

### Embed snippets

| Snippet | Use it in |
| --- | --- |
| HTML | a web page or a wiki, as an `<iframe>` of the chart page |
| Markdown | a README or a Markdown wiki, as the SVG picture linked to the interactive page |
| Notebook | a Jupyter cell, with `IPython.display.IFrame` |

The snippets use paths relative to the published folder, so they work wherever you put it. The same snippets are written to `embed.html` in a site.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Publish | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>U</kbd> |
| Close the dialog | <kbd>Esc</kbd> |

## See also

- [Export and copy](export.md) for one chart as a PNG, SVG, PDF, HTML, GIF or MP4 file, or as code.
- [Dashboards](dashboards.md) to pin charts and lay them out.
- [Notebooks](notebooks.md) for reports made from a notebook.
