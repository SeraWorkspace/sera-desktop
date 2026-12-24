# Python

[Feature guide](../FEATURES.md) › Python

Run your own Python on the open table and see the SeraPlot charts it makes, right next to the script. It is the quickest way to go beyond [scripts](scripts.md) with pandas, NumPy or any package you have installed.

![Running a Python script on the table: the output prints the best region and shows the SeraPlot chart](../gifs/python.gif)

![The Python runner with a script opened from disk: highlighted code with line numbers on the left, its SeraPlot bar chart, its printed output and a Done status on the right](../screenshots/features/19-python.png)

## What you can do

- Read the current table, after its scripts and processes, as plain rows, a pandas DataFrame or a CSV file.
- Build SeraPlot charts and see them beside the script.
- Leave a DataFrame in `result` and get it back as a dataset, ready to chart, filter or export.
- Read printed output and errors, with the line in your script.
- Open a `.py` file from your computer, and save the script as one.
- Use any interpreter, such as a virtual environment's `python`.

## How to

1. Open a dataset and run *Data › Run Python script…*.
2. Write the script, or click **Open .py…** to load one from your computer. **Open file…** in the [Scripts](scripts.md) panel opens a `.py` here too. It gets three variables:

   | Variable | What it holds |
   | --- | --- |
   | `rows` | The rows as a list of dicts, numbers already converted |
   | `df` | A pandas DataFrame, when pandas is installed and the script uses it |
   | `table_path` | The path of a CSV copy of the table |

   Set `result` to a DataFrame to [bring it back as a dataset](#bring-a-result-back-as-a-dataset).

3. Pass charts to `show(chart, "title")`, or leave them in variables:

   ```python
   import seraplot as sp

   totals = {}
   for row in rows:
       totals[row["region"]] = totals.get(row["region"], 0) + row["revenue"]

   show(sp.bar("Revenue by region", labels=list(totals), values=list(totals.values())))
   ```

4. Press <kbd>Ctrl</kbd> <kbd>Enter</kbd> or **Run**. The charts appear in the *Output* pane, and its status gives the outcome, the time taken and the number of charts. Printed text and errors show below them.

## Bring a result back as a dataset

![A pandas script summing revenue by month and channel: the Output pane names the result dataset, its rows and columns, with an Open button](../gifs/python-result.gif)

A pandas or polars DataFrame (or Series) left in a variable named `result` comes back to the app when the run succeeds:

```python
result = (
    df.assign(month=df["day"].str[:7])
      .groupby(["month", "channel"], as_index=False)["revenue"].sum()
)
```

The *Output* pane names the new dataset `result` with its rows and columns, and **Open** shows it in the grid. It is listed under *Datasets*, linked to the file it came from, and a new run replaces it rather than adding another. A named index becomes columns. When `result` holds something else, such as a list, the pane says so and nothing is added.

![The Output pane after a run: the result dataset with 72 rows and 3 columns from daily-sales.csv, an Open button, and the SeraPlot line chart of revenue by month](../screenshots/features/64-python-result.png)

![The result dataset open in the grid: revenue by month and channel, listed under Datasets beside the daily sales it came from](../screenshots/features/65-python-result-grid.png)

The table goes through Arrow when pyarrow is installed, and CSV otherwise. To keep working on a DataFrame across many steps, use a [notebook](notebooks.md#send-app-data-to-the-notebook), whose frames come back the same way.

**Save as…** writes the script to a `.py` file, and **Example** starts again from the example above. The **Interpreter** field takes any Python path; the last one used is remembered, and so is the script.

## Good to know

- The script runs in the file's folder with your Python and its packages, so it can read and write files: it is your code, run on your computer.
- A run stops after two minutes.
- In a live session only the host can run Python. Every run is recorded in the [activity journal](activity-journal.md).

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Run the script | <kbd>Ctrl</kbd> <kbd>Enter</kbd> |
| Indent | <kbd>Tab</kbd> |

## See also

- [Notebooks](notebooks.md) for cell-by-cell work with a persistent kernel
- [Export and copy](export.md#formats) to get a chart back as Python code
