fn grouped(whole: u64) -> String {
    let digits = whole.to_string();
    let head = digits.len() % 3;

    digits
        .char_indices()
        .fold(String::new(), |mut out, (at, digit)| {
            if at > 0 && (at + 3 - head) % 3 == 0 {
                out.push(',');
            }

            out.push(digit);
            out
        })
}

pub fn number(value: f64) -> String {
    if !value.is_finite() {
        return value.to_string();
    }

    let sign = if value < 0.0 { "-" } else { "" };
    let size = value.abs();

    let body = match size {
        s if s >= 1_000.0 => grouped(s.round() as u64),
        s if s >= 100.0 => format!("{s:.0}"),
        s if s >= 10.0 => trimmed(format!("{s:.1}")),
        s if s >= 1.0 => trimmed(format!("{s:.2}")),
        0.0 => "0".into(),
        s => trimmed(format!("{s:.3}")),
    };

    match body.as_str() {
        "0" => body,
        _ => format!("{sign}{body}"),
    }
}

fn trimmed(text: String) -> String {
    match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text,
    }
}

pub fn percent(share: f64) -> String {
    let points = share * 100.0;

    match points {
        p if p >= 10.0 || p == 0.0 => format!("{p:.0} %"),
        p => format!("{} %", trimmed(format!("{p:.1}"))),
    }
}

pub fn counted(n: usize, noun: &str) -> String {
    match n {
        1 => format!("1 {noun}"),
        _ => format!("{} {noun}s", number(n as f64)),
    }
}

pub fn quoted(name: &str) -> String {
    format!("`{name}`")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_numbers_people_read() {
        assert_eq!(number(1_234_567.8), "1,234,568");
        assert_eq!(number(-12_345.0), "-12,345");
        assert_eq!(number(999.4), "999");
        assert_eq!(number(12.34), "12.3");
        assert_eq!(number(3.0), "3");
        assert_eq!(number(0.04567), "0.046");
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0001), "0");
        assert_eq!(percent(0.123), "12 %");
        assert_eq!(percent(0.0123), "1.2 %");
        assert_eq!(quoted("a b"), "`a b`");
        assert_eq!(counted(1, "row"), "1 row");
        assert_eq!(counted(1200, "row"), "1,200 rows");
    }
}
