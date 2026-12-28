use super::design::Design;

#[derive(Clone, Debug, PartialEq)]
pub struct Prep {
    pub mean: Vec<f64>,
    pub scale: Vec<f64>,
}

impl Prep {
    pub fn fit(design: &Design, rows: &[u32]) -> Self {
        let width = design.width;
        let mut sums = vec![(0.0, 0.0, 0usize); width];

        rows.iter().for_each(|&r| {
            design
                .row(r as usize)
                .iter()
                .zip(sums.iter_mut())
                .filter(|(v, _)| v.is_finite())
                .for_each(|(v, (sum, squares, n))| {
                    *sum += v;
                    *squares += v * v;
                    *n += 1;
                })
        });

        let (mean, scale) = sums
            .into_iter()
            .map(|(sum, squares, n)| match n {
                0 => (0.0, 1.0),
                n => {
                    let mean = sum / n as f64;
                    let spread = (squares / n as f64 - mean * mean).max(0.0).sqrt();
                    (mean, if spread > 1e-12 { spread } else { 1.0 })
                }
            })
            .unzip();

        Self { mean, scale }
    }

    pub fn apply(&self, raw: &[f64], out: &mut Vec<f64>) {
        out.extend(
            raw.iter()
                .zip(self.mean.iter().zip(&self.scale))
                .map(|(v, (mean, scale))| match v.is_finite() {
                    true => (v - mean) / scale,
                    false => 0.0,
                }),
        );
    }

    pub fn matrix(&self, design: &Design, rows: &[u32]) -> Vec<f64> {
        let mut out = Vec::with_capacity(rows.len() * design.width);

        rows.iter()
            .for_each(|&r| self.apply(design.row(r as usize), &mut out));

        out
    }
}
