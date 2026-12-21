#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Validity {
    words: Vec<u64>,
    len: usize,
    nulls: usize,
}

impl Validity {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            words: Vec::with_capacity(capacity.div_ceil(64)),
            len: 0,
            nulls: 0,
        }
    }

    pub fn from_words(mut words: Vec<u64>, len: usize) -> Self {
        words.truncate(len.div_ceil(64));
        if let (Some(last), 1..) = (words.last_mut(), len % 64) {
            *last &= (1 << (len % 64)) - 1;
        }
        let valid: usize = words.iter().map(|w| w.count_ones() as usize).sum();
        Self {
            words,
            len,
            nulls: len - valid.min(len),
        }
    }

    pub fn words(&self) -> &[u64] {
        &self.words
    }

    pub fn push(&mut self, valid: bool) {
        let (word, bit) = (self.len / 64, self.len % 64);
        if word == self.words.len() {
            self.words.push(0);
        }
        if valid {
            self.words[word] |= 1 << bit;
        } else {
            self.nulls += 1;
        }
        self.len += 1;
    }

    pub fn get(&self, index: usize) -> bool {
        index < self.len && self.words[index / 64] >> (index % 64) & 1 == 1
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn nulls(&self) -> usize {
        self.nulls
    }

    pub fn is_dense(&self) -> bool {
        self.nulls == 0
    }

    pub fn iter(&self) -> impl Iterator<Item = bool> + '_ {
        (0..self.len).map(|i| self.get(i))
    }

    pub fn bytes(&self) -> usize {
        self.words.len() * 8
    }

    pub fn extend(&mut self, other: &Validity) {
        match self.len % 64 {
            0 => {
                self.words.truncate(self.len / 64);
                self.words.extend_from_slice(&other.words);
                self.len += other.len;
                self.nulls += other.nulls;
            }
            _ => other.iter().for_each(|valid| self.push(valid)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bits(pattern: &[bool]) -> Validity {
        let mut validity = Validity::default();
        pattern.iter().for_each(|b| validity.push(*b));
        validity
    }

    #[test]
    fn extends_on_word_boundaries_and_in_the_middle_of_a_word() {
        let tail = bits(&[true, false, true]);
        for head in [64, 5, 0] {
            let mut joined = bits(&vec![true; head]);
            joined.extend(&tail);
            assert_eq!(joined.len(), head + 3);
            assert_eq!(joined.nulls(), 1);
            assert_eq!(
                joined.iter().skip(head).collect::<Vec<_>>(),
                vec![true, false, true]
            );
        }
    }

    #[test]
    fn tracks_bits_across_word_boundaries() {
        let mut validity = Validity::with_capacity(130);
        (0..130).for_each(|i| validity.push(i % 3 != 0));
        assert_eq!(validity.len(), 130);
        assert_eq!(validity.nulls(), 44);
        assert!(!validity.get(0) && validity.get(1) && validity.get(65) && !validity.get(129));
        assert!(!validity.get(500));
    }

    #[test]
    fn dense_until_a_null_arrives() {
        let mut validity = Validity::default();
        validity.push(true);
        assert!(validity.is_dense());
        validity.push(false);
        assert!(!validity.is_dense());
        assert_eq!(validity.iter().collect::<Vec<_>>(), vec![true, false]);
    }
}
