# Opening data

[Feature guide](../FEATURES.md) › Opening data

Sera Desktop reads delimited text, JSON, GeoJSON, Parquet, Arrow, spreadsheets, SQLite databases and PostgreSQL, MySQL and SQL Server servers, from your disk, from a URL or from the clipboard. Everything detectable is detected for you: delimiter, encoding, header row, column types and dates.

![Opening an Excel workbook and picking its sheets, then a SQLite database with a SQL query typed in](../gifs/opening-data.gif)

![The start screen with its start actions, the recent files and the bundled samples](../screenshots/features/01-welcome.png)

## What you can do

- Open one or several files at once, or drop them anywhere on the window.
- Reopen any of the last eight files in one click from the start screen.
- Try the app on a bundled sample: flower measurements, server latency or retail sales.
- Pick the sheets of a workbook, or the tables, views and SQL queries of a database.
- Connect to PostgreSQL, MySQL, MariaDB or SQL Server, with the password kept in the system keychain.
- Download a file over HTTPS with a progress bar and a **Cancel** button.
- Paste a range copied from Excel, LibreOffice or Google Sheets as a new dataset.
- Keep working while a large file loads, and reopen it instantly later thanks to the disk cache.
- Follow live data from a growing file, a TCP or UDP socket or a serial port, record it and replay it later.

## Supported formats

| Kind | Extensions | Notes |
| --- | --- | --- |
| Delimited text | `.csv` `.tsv` `.txt` `.dat` `.psv` `.ssv` `.tab` | Delimiter, encoding (UTF-8, UTF-16, Windows-1252) and header row detected |
| JSON | `.json` `.ndjson` `.jsonl` | Nested objects become dotted columns such as `metrics.latency` |
| GeoJSON | `.geojson` | One row per feature: its `id`, its properties as columns, the `geometry` type, the `longitude` and `latitude` of its centre and, for polygons and lines, the `shape` itself, ready for [maps that draw your own points and shapes](geojson.md) |
| Parquet and Arrow | `.parquet` `.arrow` `.feather` `.ipc` `.arrows` | Loaded column by column; Snappy, LZ4, Zstandard and gzip read as they are |
| Spreadsheets | `.xlsx` `.xlsm` `.xlsb` `.xls` `.ods` | Header row detected, dates kept as dates, one dataset per sheet |
| SQLite | `.sqlite` `.sqlite3` `.db` `.db3` | Tables, views or a read-only SQL query, one dataset each |
| Database servers | `.seradb` | PostgreSQL, MySQL and MariaDB, SQL Server: tables, views or a read-only query |
| Projects | `.sera` | See [Projects and recovery](projects-and-recovery.md) |
| Notebooks | `.ipynb` | See [Notebooks](notebooks.md) |

[Plugins](plugins.md) can add more formats; they join the open dialog and drag and drop.

## How to

### Open a file

*File › Open dataset or project…* (<kbd>Ctrl</kbd> <kbd>O</kbd>) opens one or several files. Each file becomes a dataset in the **Datasets** panel; opening a file that is already open just selects it.

The start screen lists the files you opened last, newest first, with their folder, their size in rows and columns and when you opened them. Click one to reopen it; the cross on its right removes it from the list, and a file that has moved or been deleted drops out of the list by itself.

Files are read in the background: the window stays usable while a large file loads, and the status bar shows how far the read has got, with a **Cancel** button that stops it at once. Files over 1 MiB are memory-mapped and parsed on every core: 2 million rows take about 150 ms.

### Pick sheets from a workbook

![The sections dialog listing the Sales, Grid and Empty sheets of a workbook](../screenshots/features/09-excel-sheets.png)

When a workbook has several sheets, Sera Desktop asks which ones to open: tick one or more and press **Open**. Each sheet becomes its own dataset, named `book.xlsx › Sheet`, with its own processes, and a saved project remembers the sheet.

### Query a SQLite database

![The sections dialog listing the tables and views of a SQLite database with a SQL query typed below](../screenshots/features/10-sqlite-query.png)

A database opens the same dialog with its tables and views, plus a **SQL query** field. Tick tables, type a query, or both; <kbd>Ctrl</kbd> <kbd>Enter</kbd> in the query field opens everything. Long queries get a short name such as `shop.db › SELECT region, ROUND(SUM(amount)…`.

The database is read from a private in-memory copy and only statements that read data are allowed, so the file on disk is never modified. A query that writes, or that names a missing table, shows *the query cannot run* with SQLite's reason.

### Connect to a database server

*File › Connect to a database…* (also on the start screen) connects to PostgreSQL, MySQL or MariaDB, and SQL Server. Fill in the host, port (the default is shown), database, user and password, tick **Encrypt the connection** for TLS, and press **Save and open**. The connection is saved by name and listed at the top of the dialog next time: click it to open it again, the pencil to edit it, the cross to remove it. Passwords never touch the disk: they are kept in the system keychain (Windows Credential Manager, macOS Keychain, the Secret Service on Linux).

Opening a connection shows the same dialog as a SQLite file: tick tables and views, type a query, or both. Queries run in a read-only transaction that is rolled back afterwards, and only statements that read data are accepted. Rows stream into the table as they arrive and the status bar can cancel a long query. A saved project reopens the connection and the query.

### Open a file from a URL

![The Open from URL dialog with an HTTPS address typed in](../screenshots/features/11-open-url.png)

*File › Open from URL…* (<kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd>) downloads any readable file over HTTPS with the operating system's certificates. A progress bar shows how much has arrived; **Cancel** stops it and removes the partial file. Server errors show in the dialog so you can fix the address, and recent addresses are suggested as you type.

An address without an extension, such as an API endpoint, is named from the server's content type (`text/csv` becomes a `.csv` file). Downloaded workbooks and databases still ask for their sheets or tables. Downloads are kept in the `downloads` folder next to the settings and recorded in the [activity journal](activity-journal.md).

### Paste a table

Copy a range in a spreadsheet and press <kbd>Ctrl</kbd> <kbd>V</kbd> anywhere outside a text field, or run *Data › Paste table from clipboard*. The table opens as a new dataset.

### Follow a live stream

![A recorded sensor file replayed as a live stream: the table and the line chart grow with every line that arrives](../gifs/live-streams.gif)

![A recording replayed as a live stream, its line chart growing while the status bar counts the lines](../screenshots/features/39-live-stream.png)

*Data › Open a live stream…* opens a table that keeps growing while data arrives. Pick the source and give its address:

| Source | Address | Ends |
| --- | --- | --- |
| Growing file | the path of a file another program appends to | never, it keeps following the file |
| TCP socket | `host:port` of a server that sends lines | when the server closes the connection |
| UDP port | `address:port` to listen on, one line per datagram | never |
| Serial port | `COM3` on Windows, `/dev/ttyUSB0` on Linux and macOS | never |
| Recording | a file saved from an earlier stream | at the end of the file, replayed at a steady pace |

Each line is either a CSV row, with the header as the first line, or a JSON object. The first line decides which. The table, its processes, scripts and the chart built on it refresh twice a second, so a [Pulse](charts.md) or line chart moves as the values come in. The status bar shows *Live* and the number of lines received.

Every line is recorded as it arrives. *Data › Save the stream recording…* keeps a copy anywhere you like, and the **Recording** source plays it back later, so a session captured on the bench can be replayed at the desk. *Data › Stop the live stream* stops reading and keeps what was received. Closing the dataset ends its stream.

### Reopen large files instantly

Files of 1 MiB or more are also saved in a parsed form in the cache folder, so reopening an unchanged file, even after a restart, skips parsing. The **Cache** panel shows how much is stored (up to 4 GiB, oldest out first), with a SeraPlot bar for the share of the memory and disk budgets in use, and *Data › Clear disk cache* empties it.

## Good to know

- The delimiter is picked among comma, tab, semicolon and pipe, the header is judged on the first 32 lines, and the encoding is read from the first 4 KiB: UTF-8 or UTF-16 with or without a byte order mark, else Windows-1252.
- A file opened from a URL is kept in the `downloads` folder next to your settings, one subfolder per address, so opening the same address again replaces it. The file is named after the address, and the server's content type sets its format when the name does not.
- Spreadsheet dates stored as Excel serial numbers are read as real dates.

## Shortcuts

| Action | Shortcut |
| --- | --- |
| Open dataset or project | <kbd>Ctrl</kbd> <kbd>O</kbd> |
| Open from URL | <kbd>Ctrl</kbd> <kbd>Shift</kbd> <kbd>O</kbd> |
| Paste a table | <kbd>Ctrl</kbd> <kbd>V</kbd> outside a text field |
| Open the ticked sections and the query | <kbd>Ctrl</kbd> <kbd>Enter</kbd> in the SQL field |

## See also

- [Grid and column profiles](grid-and-profiles.md) for what you see once the data is open
- [Projects and recovery](projects-and-recovery.md) to save the set of open files
