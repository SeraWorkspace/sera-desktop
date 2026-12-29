# Analysis templates

[Feature guide](../FEATURES.md) › Analysis templates

Cohorts, funnels, RFM segments, ABC classes and churn are rebuilt by hand in every company. Here you pick a template, say which column plays which role, and get a dataset, a SeraPlot chart and the pandas code that gives the same table. The result stays live: when the source file changes, the analysis runs again.

![Running analysis templates on an orders export: cohort retention drawn as a SeraPlot heatmap, then an ABC / Pareto split of products saved as a new dataset](../gifs/analysis-templates.gif)

![The Analysis templates dialog on cohort retention: customers grouped by their first month, the retention matrix as a SeraPlot heatmap, the key numbers and the first rows of the result](../screenshots/features/84-analysis-templates.png)

## What you can do

| Template | Roles | What you get |
| --- | --- | --- |
| **Funnel** | User, step, segment (optional) | Users who reached each step and every step before it, the conversion from the first step and from the step before, and the drop-off, per segment. The steps are typed in order, or ordered by how many users reach them |
| **Cohort retention** | User, activity date | Users grouped by the day, week, month, quarter or year of their first activity, then how many are active again 1, 2, 3… periods later, as a retention matrix and a heatmap |
| **RFM segmentation** | Customer, order date, amount | Recency, frequency and spend per customer, each scored from 1 to 5 by quintile, and named segments such as *Champions*, *Loyal*, *At risk* or *Hibernating* |
| **ABC / Pareto** | Item, value | Items ranked by total value with their share and cumulative share, split into A, B and C classes at the limits you choose (80 % and 95 % by default) |
| **Lifetime and churn** | Customer, order date, revenue (optional) | First and last order, number of orders, lifetime in days, days since the last order, and who has churned after the number of days you set |

Every template gives:

- a **dataset** you can filter, chart, export or send to a notebook like any other;
- a **SeraPlot chart**: a heatmap for cohorts, a funnel for funnels, bars for RFM segments, Pareto and churn;
- a **plain summary**, such as *8 of 12 items (66.67%) make 79.4% of amount*, and its key numbers;
- the **pandas code** that gives the same table from the same columns.

## How to

1. Open a dataset and run *Data › Run an analysis template…* from the menu or the command palette.
2. Pick a template on the left. The columns are chosen for you by type; change any role with its list. Only number columns are offered for amounts and values, and only date columns for dates.
3. Set the options of the template, such as the cohort period, the ordered steps of a funnel, the class limits or the churn delay.
4. Read the result underneath as you change things: the summary, the numbers, the chart and the first rows.
5. Press **Create dataset**. The result opens as a new dataset, saved as Parquet in the app's data folder.

![ABC / Pareto on products: twelve products ranked by revenue with their cumulative share drawn over the bars, and the A, B and C classes](../screenshots/features/85-analysis-pareto.png)

## Good to know

- The statistics are worked out in Rust and match the pandas code they show: the test suite runs each template on the same files as the generated code and compares every cell.
- When the source file changes on disk, or its processes or scripts change it, each analysis made from it runs again with the same roles and options and its dataset is reloaded in place. This lasts while the app is open: after you close it, the dataset keeps its last result, and running the template again links it back.
- Missing values are left out the way pandas leaves them out: a row without a user, a customer or a date does not count, and an empty amount adds nothing.
- RFM scores rank customers first, so equal values still split into five groups, as `pd.qcut(values.rank(method="first"), 5)` does.
- The chart stays readable on long histories: it draws the 24 most recent cohorts over at most 24 periods, the 8 largest segments of a funnel and the first 40 items of a Pareto. A line under the chart says how many are drawn; the dataset and the pandas code always hold them all.
- Cohort weeks start on Monday and are labelled the way pandas prints weekly periods, such as `2024-12-30/2025-01-05`.
- [Plugins](plugins.md) can add templates through the `analyses` extension point: a Rhai function receives the table and the chosen columns and returns a table, a summary and a chart.

## Shortcuts

| Action | Keys |
| --- | --- |
| Command palette, then *Run an analysis template* | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Close the dialog | <kbd>Esc</kbd> |

## See also

- [Insights](insights.md) for facts the app finds on its own
- [Charts](charts.md) to chart the result dataset further
- [Notebooks](notebooks.md) to continue from the pandas code
