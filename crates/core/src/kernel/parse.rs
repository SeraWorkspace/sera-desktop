const ZEROS: u64 = 0x3030_3030_3030_3030;
const HIGH: u64 = 0xF0F0_F0F0_F0F0_F0F0;
const SIX: u64 = 0x0606_0606_0606_0606;
const EXACT: usize = 15;
const POWERS: [f64; EXACT + 1] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

fn eight_digits(chunk: u64) -> bool {
    chunk & HIGH == ZEROS && chunk.wrapping_add(SIX) & HIGH == ZEROS
}

fn eight(chunk: u64) -> u64 {
    let v = chunk - ZEROS;
    let v = v * 10 + (v >> 8);
    ((v & 0x0000_00FF_0000_00FF).wrapping_mul(100 + (1_000_000 << 32))
        + ((v >> 16) & 0x0000_00FF_0000_00FF).wrapping_mul(1 + (10_000 << 32)))
        >> 32
}

fn digits(bytes: &[u8], mut value: u64) -> (u64, usize) {
    let mut used = 0;
    while let Some(chunk) = bytes.get(used..used + 8) {
        let chunk = u64::from_le_bytes(chunk.try_into().expect("eight bytes"));
        if !eight_digits(chunk) {
            break;
        }
        value = value.wrapping_mul(100_000_000).wrapping_add(eight(chunk));
        used += 8;
    }
    while let Some(digit) = bytes.get(used).filter(|b| b.is_ascii_digit()) {
        value = value.wrapping_mul(10).wrapping_add(u64::from(digit - b'0'));
        used += 1;
    }
    (value, used)
}

pub fn number(text: &str) -> Option<f64> {
    let bytes = text.as_bytes();
    let (negative, body) = match bytes.first()? {
        b'-' => (true, &bytes[1..]),
        b'+' => (false, &bytes[1..]),
        _ => (false, bytes),
    };
    let (whole, before) = digits(body, 0);
    let rest = &body[before..];
    let (mantissa, after) = match rest.first() {
        Some(b'.') => digits(&rest[1..], whole),
        Some(_) => return None,
        None => (whole, 0),
    };
    let consumed = before + after + usize::from(!rest.is_empty());
    let significant = before + after;
    if consumed != body.len() || significant == 0 || significant > EXACT {
        return None;
    }
    let value = mantissa as f64 / POWERS[after];
    Some(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_standard_parser_or_steps_aside() {
        let mut cases: Vec<String> = [
            "0",
            "7",
            "-0",
            "+5",
            "007",
            "1.",
            ".5",
            "-.25",
            "12345678",
            "123456789012345",
            "1234567890123456",
            "3.14159265358979",
            "0.1",
            "0.3",
            "-42.4200",
            "99999999.99999",
            "1e5",
            "1.2.3",
            "",
            "-",
            ".",
            "12a",
            "١٢",
            "1_000",
            " 1",
            "NaN",
        ]
        .map(String::from)
        .to_vec();
        let mut seed = 0x2545_f491_4f6c_dd1du64;
        for _ in 0..20_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let (int, frac) = (seed % 10_000_000_000, seed >> 40);
            cases.push(format!(
                "{}{int}.{frac:0>width$}",
                if seed & 1 == 1 { "-" } else { "" },
                width = (seed % 6) as usize
            ));
        }
        for case in &cases {
            if let Some(fast) = number(case) {
                assert_eq!(
                    fast.to_bits(),
                    case.parse::<f64>().unwrap().to_bits(),
                    "{case}"
                );
            }
        }
        assert_eq!(number("12345678.5"), Some(12_345_678.5));
        assert!(number("1e5").is_none() && number("").is_none() && number(".").is_none());
        assert!(number("1234567890123456").is_none());
    }
}
