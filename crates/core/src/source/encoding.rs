use std::borrow::Cow;

pub struct Encoding(
    pub &'static str,
    pub for<'a> fn(&'a [u8]) -> Option<Cow<'a, str>>,
);

const SAMPLE: usize = 4096;

const WINDOWS_1252: [char; 32] = [
    '\u{20ac}', '\u{81}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8d}', '\u{17d}', '\u{8f}',
    '\u{90}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}', '\u{9d}', '\u{17e}', '\u{178}',
];

pub const ENCODINGS: [Encoding; 6] = [
    Encoding("utf-8", utf8_bom),
    Encoding("utf-16le", utf16le_bom),
    Encoding("utf-16be", utf16be_bom),
    Encoding("utf-8", utf8),
    Encoding("utf-16", utf16_bare),
    Encoding("windows-1252", windows_1252),
];

fn utf8_bom(bytes: &[u8]) -> Option<Cow<'_, str>> {
    bytes.strip_prefix(b"\xef\xbb\xbf").and_then(utf8)
}

fn utf8(bytes: &[u8]) -> Option<Cow<'_, str>> {
    std::str::from_utf8(bytes).ok().map(Cow::Borrowed)
}

fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Cow<'static, str> {
    let units = bytes.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
    Cow::Owned(
        char::decode_utf16(units)
            .map(|c| c.unwrap_or('\u{fffd}'))
            .collect(),
    )
}

fn utf16le_bom(bytes: &[u8]) -> Option<Cow<'_, str>> {
    bytes
        .strip_prefix(b"\xff\xfe")
        .map(|rest| utf16(rest, u16::from_le_bytes))
}

fn utf16be_bom(bytes: &[u8]) -> Option<Cow<'_, str>> {
    bytes
        .strip_prefix(b"\xfe\xff")
        .map(|rest| utf16(rest, u16::from_be_bytes))
}

fn zeros(bytes: &[u8], parity: usize) -> usize {
    bytes
        .iter()
        .take(SAMPLE)
        .skip(parity)
        .step_by(2)
        .filter(|b| **b == 0)
        .count()
}

fn utf16_bare(bytes: &[u8]) -> Option<Cow<'_, str>> {
    let half = bytes.len().min(SAMPLE) / 2;
    let (even, odd) = (zeros(bytes, 0), zeros(bytes, 1));
    match (even * 3 > half, odd * 3 > half) {
        (false, true) => Some(utf16(bytes, u16::from_le_bytes)),
        (true, false) => Some(utf16(bytes, u16::from_be_bytes)),
        _ => None,
    }
}

fn windows_1252(bytes: &[u8]) -> Option<Cow<'_, str>> {
    Some(Cow::Owned(
        bytes
            .iter()
            .map(|&b| match b {
                0x80..=0x9f => WINDOWS_1252[(b - 0x80) as usize],
                _ => b as char,
            })
            .collect(),
    ))
}

pub fn decode(bytes: &[u8]) -> (&'static str, Cow<'_, str>) {
    ENCODINGS
        .iter()
        .find_map(|Encoding(name, read)| read(bytes).map(|text| (*name, text)))
        .expect("windows-1252 decodes every byte")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16_bytes(text: &str, unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
        text.encode_utf16().flat_map(unit).collect()
    }

    #[test]
    fn utf8_borrows_and_drops_its_byte_order_mark() {
        let (name, text) = decode("café,1\n".as_bytes());
        assert_eq!((name, &*text), ("utf-8", "café,1\n"));
        assert!(matches!(text, Cow::Borrowed(_)));
        assert_eq!(&*decode(b"\xef\xbb\xbfa,b").1, "a,b");
    }

    #[test]
    fn utf16_is_read_with_or_without_a_byte_order_mark() {
        let le = utf16_bytes("ville,été\n", u16::to_le_bytes);
        let be = utf16_bytes("ville,été\n", u16::to_be_bytes);
        let with_mark = [b"\xff\xfe".as_slice(), &le].concat();
        assert_eq!(decode(&with_mark), ("utf-16le", Cow::from("ville,été\n")));
        assert_eq!(decode(&le), ("utf-16", Cow::from("ville,été\n")));
        assert_eq!(decode(&be), ("utf-16", Cow::from("ville,été\n")));
    }

    #[test]
    fn invalid_utf8_falls_back_to_windows_1252() {
        let (name, text) = decode(b"caf\xe9,\x80 5\n");
        assert_eq!((name, &*text), ("windows-1252", "café,€ 5\n"));
    }
}
