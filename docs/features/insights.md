# Insights

[Feature guide](../FEATURES.md) › Insights

**Insights** looks through the open dataset as soon as it opens and ranks what stands out: outliers, trends, breaks and seasons in time series, strong correlations, a few values that hold most of a total, segments that drive a metric, missing-data patterns, duplicates and lopsided columns. Each finding is a card with a plain sentence, the test behind it with its numbers, and a SeraPlot chart that shows it.

![Opening the Insights view on a year of orders, reading the test behind a finding, opening a correlation as a chart and dismissing a card](../gifs/insights.gif)

![The Insights view on a million orders, with cards for a strong correlation, a concentrated customer base, outliers and a yearly season, each with its SeraPlot chart](../screenshots/features/80-insights.png)

## What you can do

- See the notable facts of a table in a second or two, ranked by strength, without writing code.
- Read why each one was found: the test, its numbers, and the rows and columns it rests on.
- Open a finding as a full chart, pin it to the dashboard or send it to a notebook as pandas and SeraPlot code.
- Jump to the rows a finding cites in the grid.
- Dismiss findings you already know about; they stay dismissed for that file.

## How to

Switch to *View › Insights* (<kbd>Ctrl</kbd> <kbd>4</kbd>), or click **Insights** next to Data, Chart and Dashboard in the toolbar. The detectors start as soon as a dataset opens, in the background, and each card appears as its detector answers. The header shows how many detectors are still running, then how many findings came out of how many rows.

Every card has:

- **A sentence** such as *`region` drives `revenue`: region = West averages 79.5, 1.6× the rest*. Column names are in code style.
- **A SeraPlot chart** bound to the same columns: a scatter for a correlation, a line over time for a trend, a season or a break, a box plot for outliers, bars for the leading values of a concentration or the groups of a segment, a histogram for a skewed column. It follows the app look, like every chart in the app.
- **The test**: click its name to see the numbers, for example Pearson's r and r², the Tukey fences and the farthest value, or η² with the segment and rest means.
- **Actions**: **Open** switches to Chart mode with the same columns, ready to edit; outliers open as a histogram of the column. The pin button adds it to the [dashboard](dashboards.md). The code button inserts a cell into the current [notebook](notebooks.md) that loads the data with the same processes, prints the finding and draws the chart with SeraPlot. The table button shows the cited rows in the grid. The last button dismisses the card.

![A finding opened to show its test: the Tukey fences, the median, the farthest value and how many interquartile ranges out it sits](../screenshots/features/81-insights-proof.png)

**Rescan** runs every detector again. **Show dismissed** lists the cards you put away, with a button to bring each one back.

### Detectors

| Detector | What it finds | Test |
| --- | --- | --- |
| Outliers | Values far outside the middle half of a numeric column, when they are rare | Tukey fences, 1.5 × the interquartile range, counted on every row |
| Trends | A series over time that rises or falls steadily | Least-squares line over the calendar series, with R² |
| Change points | A series that settles at a new level | Best single split of the series, mean shift over the pooled deviation |
| Sudden shifts | A one-off jump or drop between two periods | Largest step over the median absolute step |
| Seasonality | A pattern that repeats every 7 days, 12 months, 52 weeks or 24 hours | Autocorrelation of the detrended series at that lag |
| Strong correlations | Two numeric columns that move together, |r| ≥ 0.7 | Pearson's r |
| Concentration (Pareto) | A few values of a column that hold 80 % of a total or of the rows | Share of distinct values needed to reach 80 % |
| Segments that drive a metric | A category whose groups differ on a metric, and the group that differs most | Correlation ratio η², at least 0.2 |
| Missing-data patterns | Rows that miss the same set of columns | Rows grouped by the columns they miss |
| Duplicate rows | Rows that repeat an earlier row exactly | Every column hashed, then compared value by value |
| Skewed or constant columns | A long tail on one side, or a single value in every row | Sample skewness, distinct values |

### Detectors from plugins

A [plugin](plugins.md) adds a detector with the `detectors` extension point: a `title` and the name of a Rhai function that takes the table and returns a list of findings. Each finding is a map with a `statement`, an optional `score` between 0 and 1 (0.5 when left out), the `columns` it rests on, the `rows` it cites, the name of its `test` with its `numbers`, and an optional `chart` with a SeraPlot `family`, `variant` and `bindings` from parameters to columns. Its cards look and behave like the built-in ones, and a plugin turned off takes its detector with it.

```json
"contributes": { "detectors": [{ "title": "Negative amounts", "function": "negatives" }] }
```

```rhai
fn negatives(table) {
    if !table.columns.contains("amount") { return []; }
    let rows = [];
    let at = 0;
    for value in table.column("amount") {
        if type_of(value) != "()" && value < 0.0 { rows.push(at); }
        at += 1;
    }
    if rows.is_empty() { return []; }
    [#{
        statement: `${rows.len()} payments have a negative amount`,
        score: 0.9,
        columns: ["amount"],
        rows: rows,
        test: "Sign check",
        numbers: #{ negative: rows.len() },
        chart: #{ family: "histogram", bindings: #{ values: "amount" } }
    }]
}
```

Time series are built from the first date column: the app picks the finest calendar grain with data in most periods (hour, day, week, month, quarter or year), drops a partial first or last period, and sums each numeric column per period, or averages it when it is a rate, a price, a score or a small rating scale.

## Good to know

- Everything runs on your computer, with no network access and no external service. The same data gives the same cards in the same order.
- Every card cites what it rests on: the columns, how many rows, and up to 1,000 row numbers to jump to.
- On one million rows and ten columns, all detectors together take about 0.7 s in a release build; the first cards appear well before that. Detectors that compare groups or fit distributions read an evenly spaced sample of up to 200,000 rows, outliers, duplicates, missing data and time series use every row.
- Insights follow the dataset as it stands after its [scripts and processes](processes.md): filter the table and the findings are measured again.
- Dismissed cards are remembered per file in the settings, so they stay dismissed after a restart.
- The command line has the same ranking: `sera-desktop insights <file>` lists every finding with its test, and `sera-desktop bench <file>` times the insights stage.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Insights view | <kbd>Ctrl</kbd> <kbd>4</kbd> |
| Data view | <kbd>Ctrl</kbd> <kbd>1</kbd> |
| Chart view | <kbd>Ctrl</kbd> <kbd>2</kbd> |
| Dashboard | <kbd>Ctrl</kbd> <kbd>3</kbd> |

## See also

- [Data Explorer](data-explorer.md) for missing values, duplicates and correlations in a side panel.
- [Charts](charts.md) to keep working on a finding opened as a chart.
- [Dashboards](dashboards.md) for pinned findings.
- [Notebooks](notebooks.md) for the code a finding sends.
