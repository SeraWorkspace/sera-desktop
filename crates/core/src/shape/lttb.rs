pub fn lttb(points: &[(f64, f64)], budget: usize) -> Vec<(f64, f64)> {
    if budget < 3 || points.len() <= budget {
        return points.to_vec();
    }
    let every = (points.len() - 2) as f64 / (budget - 2) as f64;
    let mut picked = Vec::with_capacity(budget);
    picked.push(points[0]);
    let mut anchor = 0;
    for bucket in 0..budget - 2 {
        let start = (bucket as f64 * every) as usize + 1;
        let end = ((bucket + 1) as f64 * every) as usize + 1;
        let next_end = (((bucket + 2) as f64 * every) as usize + 1).min(points.len());
        let next = &points[end..next_end.max(end + 1).min(points.len())];
        let (cx, cy) = next.iter().fold((0.0, 0.0), |(x, y), p| (x + p.0, y + p.1));
        let (cx, cy) = (cx / next.len() as f64, cy / next.len() as f64);
        let (ax, ay) = points[anchor];
        let best = (start..end.min(points.len() - 1))
            .max_by(|&i, &j| {
                let area = |k: usize| {
                    ((ax - cx) * (points[k].1 - ay) - (ax - points[k].0) * (cy - ay)).abs()
                };
                area(i).total_cmp(&area(j))
            })
            .unwrap_or(start);
        picked.push(points[best]);
        anchor = best;
    }
    picked.push(points[points.len() - 1]);
    picked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_the_ends_and_the_spike() {
        let mut points: Vec<_> = (0..10_000)
            .map(|i| (i as f64, (i % 50) as f64 * 0.01))
            .collect();
        points[6_543].1 = 1_000.0;
        let reduced = lttb(&points, 300);
        assert_eq!(reduced.len(), 300);
        assert_eq!(reduced.first(), points.first());
        assert_eq!(reduced.last(), points.last());
        assert!(reduced.iter().any(|p| p.1 == 1_000.0));
        assert!(reduced.windows(2).all(|w| w[0].0 < w[1].0));
    }

    #[test]
    fn short_series_pass_through() {
        let points = vec![(0.0, 1.0), (1.0, 2.0)];
        assert_eq!(lttb(&points, 300), points);
    }
}
