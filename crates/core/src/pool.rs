use rayon::prelude::*;

pub fn threads() -> usize {
    rayon::current_num_threads()
}

pub fn map<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync + Send) -> Vec<R> {
    items.par_iter().map(work).collect()
}

pub fn mask(len: usize, minimum: usize, test: impl Fn(usize) -> bool + Sync + Send) -> Vec<bool> {
    match len >= minimum && threads() > 1 {
        true => (0..len).into_par_iter().map(test).collect(),
        false => (0..len).map(test).collect(),
    }
}

pub fn split<T>(items: &[T], minimum: usize) -> Vec<(usize, &[T])> {
    let size = match items.len() >= minimum && threads() > 1 {
        true => items.len().div_ceil(threads()).max(1),
        false => items.len().max(1),
    };
    items
        .chunks(size)
        .enumerate()
        .map(|(index, part)| (index * size, part))
        .collect()
}

pub fn chunks<T: Send>(
    items: &mut [T],
    minimum: usize,
    work: impl Fn(usize, &mut [T]) + Sync + Send,
) {
    let size = match items.len() >= minimum && threads() > 1 {
        true => items.len().div_ceil(threads()).max(1),
        false => items.len().max(1),
    };
    items
        .par_chunks_mut(size)
        .enumerate()
        .for_each(|(index, part)| work(index * size, part));
}

pub fn sort<T: Ord + Send>(items: &mut [T]) {
    items.par_sort_unstable();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_masks_and_splits_like_a_sequential_loop() {
        let items: Vec<u64> = (0..10_000).collect();
        assert_eq!(
            map(&items, |n| n * 2),
            items.iter().map(|n| n * 2).collect::<Vec<_>>()
        );
        let even = mask(10_000, 16, |i| i % 2 == 0);
        assert_eq!(even, (0..10_000).map(|i| i % 2 == 0).collect::<Vec<_>>());
        assert_eq!(mask(3, 16, |i| i == 1), [false, true, false]);
        let parts = split(&items, 16);
        assert_eq!(parts.iter().map(|(_, p)| p.len()).sum::<usize>(), 10_000);
        assert!(parts.iter().all(|(start, part)| part[0] == *start as u64));
        assert_eq!(split(&items[..3], 16), [(0, &items[..3])]);
        assert_eq!(split::<u64>(&[], 16).len(), 0);
        let mut filled = vec![0usize; 10_000];
        chunks(&mut filled, 16, |start, part| {
            part.iter_mut()
                .enumerate()
                .for_each(|(i, slot)| *slot = start + i)
        });
        assert_eq!(filled, (0..10_000).collect::<Vec<_>>());
        let mut shuffled: Vec<u64> = (0..1_000).map(|n| (n * 7919) % 1_000).collect();
        sort(&mut shuffled);
        assert_eq!(shuffled, (0..1_000).collect::<Vec<_>>());
    }
}
