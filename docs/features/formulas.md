# Formula columns

[Feature guide](../FEATURES.md) › Formula columns

Add a column worked out from the others with a formula, the way you would in a spreadsheet: a margin, an age in days, the year of a date, a band from an `if`, a code pulled out of a label. No code to write, a preview of the result on the first rows while you type, and the same formula ready in pandas, Polars and SQL.

![Adding a margin column: typing rev, completing it to revenue with Tab, finishing revenue - cost, watching the preview fill, reading the SQL version, then adding a band with if and filtering on it](../gifs/formulas.gif)

![The formula editor: the name margin, the formula revenue - cost, its first rows next to revenue and cost with the type number, the pandas code underneath, and the reference of every function on the right](../screenshots/features/80-formula-editor.png)

## What you can do

- Add a column from a formula with arithmetic, comparisons, `if` and `case`, empty-cell handling, date parts and differences, text cutting and matching, regular expressions and rounding: 52 functions, each documented in the editor with an example.
- Type with completion on column and function names, and see the result and its type on the first rows before adding it.
- Read where a formula is wrong: the message names the problem and the faulty part is underlined.
- Filter, sort, chart, pin and export the new column like any other, and build a formula on top of an earlier one.
- Replace an existing column by giving the formula its name, for example to clean it.
- Get the formula as pandas, Polars or SQL, and find it in the code panel and the notebook steps with the other processes.

## How to

### Add a formula column

1. Open a dataset and run *Data › Add a formula column…*, pick **Add a formula column** in **Add a process…** of the [Processes](processes.md) panel, or right-click a column header and choose **Add a formula column…** to start from that column.
2. Name the column in **Name**.
3. Write the formula in **Formula**. Suggestions appear as you type: <kbd>↑</kbd> <kbd>↓</kbd> to move, <kbd>Tab</kbd> or <kbd>Enter</kbd> to insert, <kbd>Esc</kbd> to close them. Clicking a function in the reference on the right inserts it too.
4. Read **First rows**: the columns the formula uses, then its result, with the type it will have. The tabs underneath show the formula in pandas, Polars and SQL.
5. Press **Add column** or <kbd>Enter</kbd>. The column appears at the end of the grid and the formula becomes a step of the Processes panel.

To change it later, open the step in the Processes panel: edit the name or the formula in place, or press **Open the formula editor** to get the preview and the reference back.

![Daily sales with the margin and band formula columns at the end of the grid, kept to the rows where band is high, with both formulas and the filter in the Processes panel](../screenshots/features/81-formula-column.png)

### Write a formula

| You write | It means |
| --- | --- |
| `revenue`, `[order date]` | A column. Put names with spaces or symbols in square brackets |
| `12`, `0.5`, `"North"`, `'North'` | Numbers and text. `true`, `false` and `null` (an empty cell) are values too |
| `+ - * / % ^` | Add, subtract, multiply, divide, remainder and power |
| `&` | Join texts: `city & " " & postcode` |
| `= <> < <= > >=` | Compare numbers, dates or texts; `==` and `!=` work too |
| `and`, `or`, `not` | Combine conditions; `&&`, `||` and `!` work too |
| `( )` | Group, as in `(revenue - cost) / revenue` |

A calculation with an empty cell gives an empty cell, so does a division by zero. `coalesce(discount, 0)` replaces empty cells, `is_empty(email)` finds them. Comparisons follow the case of the text; `lower()` or `normalize()` set it aside. A condition on an empty cell is neither true nor false, so `if` takes its last value.

Inside text, `\"` writes a quote and `\\` a backslash; any other backslash is kept, so regular expressions such as `"\d+"` are written as usual.

## Functions

### Numbers

| Function | What it gives | Example |
| --- | --- | --- |
| `abs(number)` | The number without its sign. | `abs(revenue - target)` |
| `ceil(number)` | The smallest whole number not below it. | `ceil(units / 12)` |
| `exp(number)` | e raised to the number. | `exp(score)` |
| `floor(number)` | The largest whole number not above it. | `floor(age / 10) * 10` |
| `ln(number)` | The natural logarithm. | `ln(revenue)` |
| `max(value, …)` | The largest of the values on the row, empty ones left out. | `max(0, revenue - cost)` |
| `min(value, …)` | The smallest of the values on the row, empty ones left out. | `min(price, list_price)` |
| `power(number, exponent)` | The number raised to the exponent, like number ^ exponent. | `power(1 + rate, years)` |
| `round(number, digits)` | The number rounded to the given number of decimals, none by default. | `round(revenue / orders, 2)` |
| `sqrt(number)` | The square root. | `sqrt(variance)` |

### Text

| Function | What it gives | Example |
| --- | --- | --- |
| `clean_text(text, options)` | The text tidied by any of: unicode, accents, spaces, lower, upper, title. | `clean_text(city, "accents spaces title")` |
| `concat(value, …)` | The values joined into one text, empty ones left out. a & b does the same. | `concat(first_name, " ", last_name)` |
| `contains(text, part)` | True where the text contains the part, case included. | `contains(product, "Pro")` |
| `ends_with(text, part)` | True where the text ends with the part. | `ends_with(email, ".fr")` |
| `left(text, count)` | The first characters of the text. | `left(postcode, 2)` |
| `len(text)` | The number of characters. | `len(product_code)` |
| `lower(text)` | The text in lower case. | `lower(email)` |
| `mid(text, start, count)` | Characters from a position, counted from 1. | `mid(sku, 3, 4)` |
| `normalize(text)` | The text without accents, in lower case, with single spaces, to compare spellings. | `normalize("  Évry  Courcouronnes ")` |
| `number(text)` | The text read as a number, empty when it is not one. | `number(left(code, 3))` |
| `parse_number(text, format)` | The number written in the text, with its currency, thousands, percent sign or brackets for a negative; the format is auto, en, fr, de or ch. | `parse_number("1 234,56 €", "fr")` |
| `regex_extract(text, pattern, group)` | The first match of the pattern, or of its first bracketed group. | `regex_extract(label, "[A-Z]{2}-\d+")` |
| `regex_match(text, pattern)` | True where the pattern matches somewhere in the text. | `regex_match(email, "@example\.com$")` |
| `regex_replace(text, pattern, with)` | Every match of the pattern replaced; $1 inserts the first group. | `regex_replace(phone, "[^0-9]", "")` |
| `replace(text, find, with)` | The text with every occurrence of find replaced. | `replace(phone, " ", "")` |
| `right(text, count)` | The last characters of the text. | `right(invoice, 4)` |
| `split_part(text, separator, index)` | The part at the index, counted from 1, after splitting on the separator, spaces trimmed. | `split_part("Paris - 75001", "-", 2)` |
| `starts_with(text, part)` | True where the text begins with the part. | `starts_with(sku, "EU-")` |
| `text(value)` | The value written as text. | `text(year(order_date))` |
| `trim(text)` | The text without spaces at either end. | `trim(city)` |
| `upper(text)` | The text in upper case. | `upper(country_code)` |

### Dates

| Function | What it gives | Example |
| --- | --- | --- |
| `add_days(date, count)` | The date moved by a number of days, back when negative. | `add_days(order_date, 30)` |
| `add_months(date, count)` | The date moved by whole months, kept within the month's last day. | `add_months(start_date, 12)` |
| `date(year, month, day)` | The date made of its parts, empty when it does not exist. | `date(year(order_date), 12, 31)` |
| `date_diff(start, end, unit)` | Whole days, weeks, hours, months, quarters or years from start to end; days by default. | `date_diff(order_date, ship_date, "day")` |
| `day(date)` | The day of the month, 1 to 31. | `day(order_date)` |
| `hour(date)` | The hour of the day, 0 to 23. | `hour(created_at)` |
| `month(date)` | The month of the date, 1 to 12. | `month(order_date)` |
| `parse_date(text, format)` | The date written in the text, in a format such as "%d/%m/%Y" or "%d %b %Y", detected when left out. | `parse_date("31/01/2025", "%d/%m/%Y")` |
| `quarter(date)` | The quarter of the year, 1 to 4. | `"Q" & quarter(order_date)` |
| `today()` | Today's date, worked out again each time the steps run. | `date_diff(signup_date, today(), "day")` |
| `trunc_date(date, unit)` | The first day of the date's day, week, month, quarter or year; month by default. | `trunc_date(order_date, "quarter")` |
| `week(date)` | The ISO week number, 1 to 53, weeks starting on Monday. | `week(order_date)` |
| `weekday(date)` | The day of the week, 1 for Monday to 7 for Sunday. | `if(weekday(day) >= 6, "weekend", "weekday")` |
| `year(date)` | The year of the date. | `year(order_date)` |

### Logic

| Function | What it gives | Example |
| --- | --- | --- |
| `between(value, low, high)` | True where the value lies between the two bounds, both included. | `between(order_date, date(2025, 1, 1), date(2025, 3, 31))` |
| `case(condition, value, …, otherwise)` | The value of the first condition that holds, the last value when none does. | `case(revenue > 5000, "large", revenue > 1000, "medium", "small")` |
| `coalesce(value, …)` | The first value that is not empty. | `coalesce(discount, 0)` |
| `if(condition, then, otherwise)` | The second value where the condition holds, the third one elsewhere. | `if(margin > 0, "profit", "loss")` |
| `is_empty(value)` | True where the cell is empty or only spaces. | `is_empty(email)` |
| `one_of(value, choice, …)` | True where the value equals one of the choices. | `one_of(region, "North", "East")` |
| `recode(value, find, write, …)` | The value replaced by the one paired with it, kept as it is when it has no pair. | `recode(country, "FR", "France", "DE", "Germany")` |

## Good to know

- Formula columns are worked out first, on every row of the file and in the order of their steps, before filters, sorting and calculated columns. That is why a filter or a chart can use them wherever their step sits in the panel, and why a formula can use an earlier one but not a later one.
- A formula with a problem is skipped and shows its message in the Processes panel, like any other step, and the rest keeps working.
- A formula on two million rows takes a few tens of milliseconds for arithmetic and dates, and a few hundred for text that builds new values on every row.
- `today()` is worked out again each time the steps run, so a column such as `date_diff(signup_date, today(), "day")` stays up to date.
- In `regex_replace`, `$1` inserts the first bracketed group; the pandas code writes it `\1`.
- `true` and `false` results are stored as text, so a filter such as *band equals high* or *is_late equals true* works on them.

## See also

- [Processes](processes.md) to filter on the new column, and calculated columns for running totals, ranks and period comparisons
- [Scripts and pipelines](scripts.md) for steps that go beyond one column
- [Export and copy](export.md) and the code panel to take the steps to pandas or Polars
