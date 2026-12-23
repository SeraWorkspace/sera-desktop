use std::{fmt::Write as _, ops::Range};

use crate::store::{Cell, Table};

pub const CELLS: usize = 2_000_000;

pub struct Copied(pub String, pub String, pub usize);

fn field(text: &str) -> std::borrow::Cow<'_, str> {
    match text.contains(['\t', '"', '\n', '\r']) {
        true => format!("\"{}\"", text.replace('"', "\"\"")).into(),
        false => text.into(),
    }
}

fn escaped(text: &str, out: &mut String) {
    text.chars().for_each(|c| match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' => out.push_str("&quot;"),
        '\n' => out.push_str("<br>"),
        c => out.push(c),
    })
}

fn plain(cell: &Cell<'_>) -> String {
    match cell {
        Cell::Number(n) if n.is_finite() => format!("{n}"),
        Cell::Number(_) | Cell::Empty => String::new(),
        cell => cell.to_string(),
    }
}

pub fn copy(table: &Table, rows: Range<usize>, columns: Range<usize>) -> Copied {
    let (height, width) = table.shape();
    let columns = columns.start.min(width)..columns.end.min(width);
    let wide = columns.len().max(1);
    let rows = rows.start.min(height)..rows.end.min(height).min(rows.start + CELLS / wide);
    let picked: Vec<_> = table
        .columns()
        .skip(columns.start)
        .take(columns.len())
        .collect();
    let mut tsv = String::new();
    let mut html = String::from("<table><thead><tr>");
    tsv.push_str(
        &picked
            .iter()
            .map(|(name, _)| field(name))
            .collect::<Vec<_>>()
            .join("\t"),
    );
    picked.iter().for_each(|(name, _)| {
        html.push_str("<th>");
        escaped(name, &mut html);
        html.push_str("</th>");
    });
    html.push_str("</tr></thead><tbody>");
    for row in rows.clone() {
        tsv.push_str("\r\n");
        html.push_str("<tr>");
        let cells: Vec<String> = picked
            .iter()
            .map(|(_, column)| plain(&column.cell(row)))
            .collect();
        tsv.push_str(
            &cells
                .iter()
                .map(|c| field(c))
                .collect::<Vec<_>>()
                .join("\t"),
        );
        picked.iter().zip(&cells).for_each(|((_, column), text)| {
            let _ = match column.cell(row) {
                Cell::Number(_) => write!(html, r#"<td style="mso-number-format:General">"#),
                Cell::Date(..) => write!(html, r#"<td style="mso-number-format:'yyyy\-mm\-dd'">"#),
                _ => write!(html, r#"<td style="mso-number-format:'\@'">"#),
            };
            escaped(text, &mut html);
            html.push_str("</td>");
        });
        html.push_str("</tr>");
    }
    html.push_str("</tbody></table>");
    Copied(tsv, html, rows.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::TableBuilder;

    #[test]
    fn copies_a_range_as_tsv_and_html_with_headers() {
        let mut builder = TableBuilder::new(["day", "city", "sales"]);
        builder.push_row(["2025-03-01", "Paris\tnord", "1250.5"]);
        builder.push_row(["2025-03-02", "<Nice>", ""]);
        builder.push_row(["2025-03-03", "Pau", "3"]);
        let table = builder.finish();
        let Copied(tsv, html, rows) = copy(&table, 0..2, 1..9);
        assert_eq!(rows, 2);
        assert_eq!(tsv, "city\tsales\r\n\"Paris\tnord\"\t1250.5\r\n<Nice>\t");
        assert!(html.starts_with("<table><thead><tr><th>city</th><th>sales</th></tr>"));
        assert!(html.contains("&lt;Nice&gt;"));
        assert!(html.contains(r#"<td style="mso-number-format:General">1250.5</td>"#));
        let Copied(dates, _, _) = copy(&table, 2..3, 0..1);
        assert_eq!(dates, "day\r\n2025-03-03");
    }
}
