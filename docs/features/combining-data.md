# Combining data

[Feature guide](../FEATURES.md) › Combining data

Join two open datasets on one or several keys, with the numbers of matched, unmatched and repeated keys shown before anything is applied, or append a folder of files that share a shape, such as twelve monthly exports, into one table.

![Opening the Combine dialog on two years of daily sales with the regions table, ignoring case in the keys, trying an inner join, then applying a left join and landing on the joined table](../gifs/combine.gif)

![The Combine dialog joining daily sales with the regions table on region: 8,772 of 10,965 rows have a match, 2,193 rows and one region without a match, one key repeated that adds 2,193 rows, 13,158 rows in the result, and the share of rows with a match drawn by SeraPlot](../screenshots/features/56-combine.png)

## What you can do

- Join the open dataset with any other open dataset: left, inner, right, full, anti or semi.
- Match on one key or several, ignoring spaces around the keys or their case.
- See, before applying, how many rows match on each side, how many do not, which keys are repeated on the other side and how many rows they add, and how many rows the result will have.
- Open the rows without a match, on either side, as their own dataset in one click.
- Append every file of a folder into one table, with their columns lined up by name and a `source_file` column naming the file of each row, then refresh it when new files arrive.

## How to

### Join two datasets

1. Open both datasets, select the one whose rows you want to keep, and run *Data › Combine with another dataset…*.
2. Pick the other dataset in **With** and the kind of join in **Join**.
3. **Keys** starts with a column the two datasets share. Change either side, or press **Add a key** to match on several columns, such as region and channel.
4. Tick **Ignore spaces around keys** or **Ignore case** when the two sources do not write the keys the same way.
5. Read **Before applying**, then press **Apply**.

The joined table opens as a new dataset named after both sides and the join, `daily-sales-left-regions.parquet`. It is saved as a Parquet file in the app's settings folder, so a [project](projects-and-recovery.md) reopens it, and the original files are never changed. Columns of the other dataset that have the same name as a column here get a `_right` suffix.

| Join | Rows in the result |
| --- | --- |
| Left | Every row of this dataset, with the columns of its matches; a row without a match keeps empty cells |
| Inner | Only the rows that have a match on both sides |
| Right | Every row of the other dataset, in its order, with the columns of this one when they match |
| Full | Every row of both: the matches, then this dataset's rows without one, then the other's |
| Anti | The rows of this dataset that have no match, with its own columns only |
| Semi | The rows of this dataset that have a match, once each, with its own columns only |

Left, inner and right joins return the same rows as pandas `merge(how=...)`. Empty keys never match, as in SQL. For a full join the key columns hold the key of whichever side the row comes from.

### Read the diagnosis

**Before applying** is worked out from the same matches as the join itself, so the numbers are those of the result:

| Figure | Meaning |
| --- | --- |
| Rows here have a match | Rows of this dataset whose key is found in the other |
| Rows here without a match | Rows of this dataset whose key is missing in the other; **Open these rows** opens them |
| Rows of the other without a match | Rows of the other dataset that nothing here matches; **Open these rows** opens them |
| Repeated keys | Keys that appear more than once in the other dataset, and the extra rows they add: every row here that matches such a key is repeated once per match, the classic cause of a total that grows after a join |
| Rows in the result | How many rows **Apply** will give |

The chart under it, drawn by SeraPlot, shows the share of each side's rows that found a match. The diagnosis updates as you change the keys, the join or the options.

### Append a folder of files

![Twelve monthly order exports appended into one table of 1,440 rows, with the source_file column naming the export of each row](../screenshots/features/58-folder-append.png)

1. Run *File › Append a folder of files…* and pick the folder.
2. Every file of the most common type in the folder (all the CSV files, for example) is read and appended in name order. Other files are skipped.
3. Columns are lined up by name: a column missing from one file is empty for its rows, and a column that holds numbers in one file and text in another becomes text.

The table opens as a dataset named after the folder, with a `source_file` column. When new exports land in the folder, *Data › Refresh the appended folder* reads it again and replaces the dataset.

## Good to know

- Keys are compared as they are shown in the grid, so a date matches its written form.
- The other dataset is indexed once, then each row here looks its key up in that index.
- The joined or appended table is a copy: to follow changes of the sources, apply the join again.

## See also

- [Scripts](scripts.md) to join in a pipeline that reruns when the file changes
- [Versions and data diff](versions-and-diff.md) to compare two tables row by row
- [Opening data](opening-data.md)
