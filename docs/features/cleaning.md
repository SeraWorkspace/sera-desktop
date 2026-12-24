# Cleaning steps

[Feature guide](../FEATURES.md) › Cleaning steps

Clean a messy export with clicks: amounts written the French way, dates in a format of their own, a city spelled three ways, a region only written on the first row of each block, months spread over columns. Each step says how many cells or rows it changes, with examples before and after, and becomes a step of the [Processes](processes.md) panel that you can switch off, reorder, undo and take to pandas or Polars.

![Cleaning an ERP export from the column menu: parsing French amounts, merging the spellings of each city into one, and filling the region down, with the number of changed cells shown before each step is applied](../gifs/cleaning.gif)

![The Clean dialog on the amount column: Parse numbers with the French format detected, 10,965 cells change, and five examples before and after such as 2 336,30 € becoming 2336.3](../screenshots/features/82-cleaning.png)

## What you can do

| Step | What it does |
| --- | --- |
| **Parse numbers** | Reads amounts written as text: `1 234,56 €`, `$1,234.50`, `12,5 %` (as 0.125), `(1,200)` and `1200-` as negatives. The format is detected for each value, or set to English, French, German or Swiss |
| **Parse dates** | Reads dates in a detected format or one you give, such as `%d/%m/%Y` or `%d %b %Y`; English and French month names are understood |
| **Split into columns** | One new column per part, cut on a delimiter such as `-` or on a pattern with a bracketed group for each part, named as you like |
| **Cluster similar values** | Finds spellings that only differ by case, accents, spaces, punctuation or word order, such as `Paris`, `paris ` and `PARIS`, and merges the ones you tick into the spelling you choose |
| **Map values** | Writes another value for each one, typed next to the list of values with their counts, or taken from a lookup table: another open dataset with a key column and a value column |
| **Normalize text** | Trims and collapses spaces, removes accents, unifies Unicode forms and sets the case |
| **Replace with a pattern** | Replaces every match of a regular expression; `$1` inserts the first group |
| **Fill down**, **Fill up** | Empty cells take the value above or below, as with the merged cells of a report |
| **Cap outliers**, **Remove outliers** | Brings values beyond the bounds back to them, or removes their rows; the bounds come from the quartiles and a factor of their spread (IQR, 1.5 by default) or from two percentiles |
| **Unpivot columns** | Turns picked columns, such as one per month, into rows of a name and a value |

## How to

1. Right-click a column header and choose **Clean…**, run *Data › Clean a column…*, or pick **Clean a column** in **Add a process…**.
2. Pick the step on the left. Its options start from what the column looks like: the number format, the date format, the delimiter and the number of parts, the clusters, the numeric columns to unpivot.
3. Read the result underneath: how many cells change, or how many rows there will be, with examples before and after.
4. Press **Apply**. The step is added to the Processes panel with what it changed, such as *10,965 cells changed* or *10,965 → 32,895 rows*.

Open a step in the panel to read its examples again or press **Open the cleaning editor** to change it.

![Cluster similar values on the city column: Lille, lille and LILLE merged into Lille, and the same for Marseille, Nantes, Paris and Strasbourg, with the number of cells that change and examples](../screenshots/features/83-cleaning-clusters.png)

## Good to know

- Cleaning steps run with [formula columns](formulas.md), first and in their order, on every row of the file, so the filters, sorts and charts after them see clean values.
- The original file is never changed. Switch a step off to see the raw values again.
- In the generated pandas and Polars code, parsing numbers uses a small `parse_number` function written at the top, so the code gives the same numbers as the app.
- Clusters compare a key made of the lower-case words without accents or punctuation, sorted, as OpenRefine's key collision does. The proposed spelling is the most frequent one written in mixed case, such as `Paris` rather than `PARIS` or `paris`, and you can type another.
- A step that cannot run, such as capping outliers on a text column, is skipped and shows its message in the panel.

## See also

- [Formula columns](formulas.md) for anything a step does not cover, with the same functions such as `parse_number`, `parse_date`, `recode` and `clean_text`
- [Combining data](combining-data.md) to join the cleaned table with another source
- [Data Explorer](data-explorer.md) to find missing values, duplicates and outliers first
