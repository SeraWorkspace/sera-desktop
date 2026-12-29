# Reconcile two sources

[Feature guide](../FEATURES.md) › Reconcile two sources

Check that two systems tell the same story, such as an ERP export and the warehouse: match their rows by key, compare the totals side by side, and list what is missing or different beyond a tolerance.

![The Reconcile dialog on an ERP export and a warehouse extract, with the totals per region side by side in a SeraPlot chart and the keys that differ](../screenshots/features/86-reconcile.png)

## What you can do

- Compare any two open datasets, even when their columns do not have the same names.
- See the totals of each value side by side, for all rows and per dimension, with the widest difference first.
- List the keys missing on each side and the keys whose values differ.
- Accept small differences, as an amount or as a percentage.
- Export the summary, the totals and every mismatch to an Excel workbook, or open the mismatches as a dataset.

## How to

1. Open both sources and run *Data › Reconcile two sources…*.
2. Pick the **left** and **right** sources. Columns that share a name are paired for you.
3. Under **Match rows by**, choose the column that names the same thing on both sides, such as the invoice number. **Add a key** matches on several columns.
4. Under **Compare the totals of**, choose the number columns to check.
5. Choose a column in **totals per** to split the totals, and a **tolerance** if small differences are fine.
6. Read the result, then press **Export to Excel…** or **Open the mismatches**.

![The keys that differ between the two sources, with the value on each side and the difference](../screenshots/features/87-reconcile-differences.png)

## Good to know

- When a key is on several rows, its values are added up before they are compared, so an invoice split in lines matches its total. The dialog says how many keys that concerns.
- A row whose key is empty cannot be matched. It counts in the totals, and the dialog says how many there are.
- An empty value counts as 0, so it agrees with a 0 on the other side. The dialog and the **Summary** sheet say how many there are in each compared column, on each side.
- A difference is accepted when it is within the amount or within the percentage of the larger side.
- **Ignore spaces around keys** and **Ignore case** are on, and also apply to the labels of **totals per**.
- The workbook has three sheets: **Summary**, **Totals** and **Mismatches**. The dialog lists the first 200 keys of each kind; the workbook has them all.

## Shortcuts

| Action | Keys |
| --- | --- |
| Command palette, then *Reconcile two sources* | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>P</kbd> |
| Close the dialog | <kbd>Esc</kbd> |

## See also

- [Versions and data diff](versions-and-diff.md) to compare two versions of the same dataset
- [Combining data](combining-data.md) to join two datasets into one table
- [Data contracts](data-contracts.md) to check one source on every refresh
