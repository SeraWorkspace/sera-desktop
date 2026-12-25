# Data contracts and monitors

[Feature guide](../FEATURES.md) › Data contracts and monitors

A **data contract** says what a dataset must look like: the type of each column, its range, whether it may be empty, whether its values are unique or come from a fixed list, how recent its newest date is, how many rows it has, and any rule you can write as an expression over a row. The app checks the contract every time the file opens, reloads or goes through its scripts and processes, shows what fails in the Inspector with the offending rows one click away, writes failures to the activity journal, and keeps a history of every check as a SeraPlot chart.

![Suggesting a contract from the data, saving it, then breaking a range rule and jumping to the rows that fail](../gifs/data-contracts.gif)

![The Inspector with a contract on a payments file: the history of checks drawn by SeraPlot, one rule failing with its rows, and the passing rules folded under their count](../screenshots/features/82-contract.png)

## What you can do

- Declare expectations per column and per table, or let the app suggest a contract the data meets today.
- See at a glance which open datasets pass: a green or red dot beside each name in the dataset list.
- Jump from a failing rule to the rows that break it in the grid.
- Follow how a dataset behaves over time in the monitor chart: how many rules failed at each check.
- Keep the contract with the project, as a readable `name.contract.json` file next to the data, and share it with export and import.

## How to

Open a dataset and stay in Data mode. The **Contract** section sits under the column profiles in the Inspector. Without a contract it says so, with an **Add…** button. With one, it shows *Passing* or how many rules fail, the monitor chart, each failing rule with what it found, and the passing rules folded under their count.

Click **Add…** or **Edit…** to open the editor:

- **Suggest from the data** drafts a contract from what the table holds now: its row count with a margin, each column's type, no missing cells where there are none, a range a little wider than the observed one, the list of values of a small categorical column, a unique key, and a freshness window for a date column.
- **Add rule** appends a rule. Pick the rule, the column it applies to and its settings.
- **Import…** and **Export…** read and write the contract as JSON.
- **Save** writes the file and checks the data straight away.

![The contract editor with suggested rules: row count, types, not null, unique id, allowed payment methods, an amount range and freshness](../screenshots/features/83-contract-editor.png)

### Rules

| Rule | Applies to | Settings | Fails when |
| --- | --- | --- | --- |
| Type | A column | numeric, categorical or date | The column is detected as another type |
| Range | A numeric or date column | Min, Max | A value is below Min or above Max |
| Not null | A column | Allowed missing share, 0 by default | More cells are empty than allowed |
| Unique | A column | | A value repeats an earlier one |
| Allowed values | A column | The list of values | A value is not in the list |
| Freshness | A date column | Days | The newest date is older than that many days |
| Row count | The table | Min, Max | The number of rows is outside the band |
| Expression | The table | An expression over `row`, such as `row.revenue >= row.cost` | A row does not meet it |

Expressions run in the same sandbox as [scripts](scripts.md), with a time limit and no access to files or the network.

### When the data is checked

The contract is checked when the dataset opens, when its file changes on disk and reloads, and whenever its scripts or processes change the table. Each check that sees a new state of the data or of the contract adds a point to the monitor chart, a SeraPlot line of how many rules failed; opening the same unchanged file again does not add a point. When at least one rule fails, the [activity journal](activity-journal.md) records *A data contract failed* with the dataset and the rules that failed.

Click the rows button of a failing rule to show those rows in the grid; the find bar steps through them. The first 1,000 offending rows are kept for each rule, and the count shows them all.

## Good to know

- The contract file lives next to the data, so it moves with the project and goes into version control with it. Delete every rule and save to remove it.
- The history of checks is kept on your computer, in the app's settings folder, one file per dataset, and the chart shows the last 30 checks.
- Checks follow the table as it stands after its scripts and processes, so a filter that drops bad rows makes the contract pass.
- Suggestions only describe the data as it is; tighten them before you rely on them.
- Everything runs on your computer. Nothing is sent anywhere.

## See also

- [Grid and column profiles](grid-and-profiles.md) for the Inspector and its profiles.
- [Scripts and pipelines](scripts.md) for the steps a contract checks the result of.
- [Activity journal](activity-journal.md) for recorded failures.
- [Insights](insights.md) for notable facts found without any rule.
