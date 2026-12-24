# Pivot mode

[Feature guide](../FEATURES.md) › Pivot mode

Turn a table into a pivot table: regions down the side, months across the top, the sum of revenue in the cells, with subtotals and grand totals. Drag the fields where you want them, give each value its own aggregation, show it as a share or a change, and double-click any cell to see the rows behind it.

![Building a pivot of two years of daily sales: region and year as rows, channels as columns, the sum of revenue as values, switching it to the share of the total, then charting the pivot](../gifs/pivot.gif)

![A pivot of daily sales by region and year against channels, with subtotals per region, a grand total and heat colouring](../screenshots/features/84-pivot.png)

## What you can do

- Put any field in **Rows**, **Columns**, **Values** or **Filters**, by dragging it or from its menu.
- Group date fields by day, week, month, quarter, year, fiscal year, day of week or month of year.
- Give each value its own aggregation: sum, mean, median, minimum, maximum, counts, distinct count, first, last, standard deviation, variance, percentiles, weighted mean or share of the total.
- Show a value as it is, as a percentage of its row, its column or the grand total, or as the difference from the previous period.
- Read subtotals for every level and grand totals, or switch them off.
- Colour the cells by their value with **Heat**.
- Keep only some values of a field with **Filters**.
- Double-click a cell to open its rows as a new dataset.
- Chart the pivot in one click, export it to an Excel workbook, or copy it as pandas code.

## How to

1. Open a dataset and choose **Pivot** in the toolbar, or press <kbd>Ctrl</kbd> <kbd>4</kbd>. The pivot starts with the first text column as rows and the sum of the first numeric column.
2. Drag a field from **Fields** onto **Rows**, **Columns**, **Values** or **Filters**, or click it and pick where to add it. Drag a field from one area to another to move it, and press × to remove it.
3. For a date field, choose how to group it. For a value, choose its aggregation and how to show it.
4. For a filter, press **All values** and untick the values to leave out.
5. Use **Totals** and **Heat** in the bar above the table. The bar also says how many rows and columns the pivot has and how long it took.

The layout is saved with the file, so the pivot comes back the next time you open it.

![The same pivot showing each cell as a share of the grand total, with the Values area set to Sum and % of total](../screenshots/features/85-pivot-shares.png)

### From the pivot to the rest of the app

- **Double-click a cell** to open the rows it adds up as a dataset named after the file and the cell, such as *daily-sales North Q1 2024*. A total cell opens every row of its group.
- **Chart this pivot** opens the chart builder with the first row field as labels, the first column field as groups and the first value, with the same grain for dates.
- **Excel** writes the table to an `.xlsx` workbook, one row per pivot row and one column per column and value.
- **Copy pandas** copies a `pd.pivot_table(...)` call with the same rows, columns, values, aggregations, filters and totals (`margins=True`), and the date grouping as `dt.to_period`.

## Good to know

- Totals are worked out from the rows, not from the cells, so medians, percentiles and distinct counts are exact at every level, as pandas `pivot_table(margins=True)` gives them.
- Rows with an empty value in a row or column field are left out, as pandas does.
- The table shows up to 5,000 rows and 200 columns; a note says when there are more.
- On a million rows, a pivot of three row fields and one column field takes about a quarter of a second for sums, and under a second for medians.
- Shares and differences from the previous period are worked out in the app; the pandas code gives the plain values.

## See also

- [Charts](charts.md) for the same aggregations and date grains on a chart
- [Formula columns](formulas.md) to add a field such as a margin before pivoting it
- [Export and copy](export.md) for other ways to take your data out
