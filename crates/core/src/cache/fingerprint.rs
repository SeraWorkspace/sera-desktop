use std::{fmt, hash::Hasher};

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Fingerprint(pub u64);

impl Fingerprint {
    pub fn of<T: std::hash::Hash + ?Sized>(value: &T) -> Self {
        let mut hasher = Fnv::default();
        value.hash(&mut hasher);
        Fingerprint(hasher.finish())
    }

    pub fn bytes(bytes: &[u8]) -> Self {
        let mut hasher = Fnv::default();
        hasher.write(bytes);
        Fingerprint(hasher.finish())
    }

    pub fn combine(self, other: Fingerprint) -> Self {
        Fingerprint::of(&(self.0, other.0))
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

pub struct Fnv(u64);

impl Default for Fnv {
    fn default() -> Self {
        Fnv(OFFSET)
    }
}

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        self.0 = bytes.iter().fold(self.0, |hash, byte| {
            (hash ^ *byte as u64).wrapping_mul(PRIME)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_reference_fnv1a_vectors() {
        assert_eq!(Fingerprint::bytes(b"").0, 0xcbf2_9ce4_8422_2325);
        assert_eq!(Fingerprint::bytes(b"a").0, 0xaf63_dc4c_8601_ec8c);
        assert_eq!(Fingerprint::bytes(b"foobar").0, 0x8594_4171_f739_67e8);
    }

    #[test]
    fn is_stable_and_order_sensitive() {
        let (a, b) = (Fingerprint::of("sales.csv"), Fingerprint::of("costs.csv"));
        assert_eq!(a, Fingerprint::of("sales.csv"));
        assert_ne!(a.combine(b), b.combine(a));
        assert_eq!(a.to_string().len(), 16);
    }
}
