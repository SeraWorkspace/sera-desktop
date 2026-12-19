use super::{stride, Request, Series, ShapeError, Shaped, Shaper};

pub const BUDGET: usize = 50_000;

fn shape(request: &Request<'_>) -> Result<Shaped, ShapeError> {
    let column = request.numbers("values")?;
    let numbers = column.numbers().unwrap_or_default();
    let budget = if request.budget == 0 {
        BUDGET
    } else {
        request.budget
    };
    let sample = (0..numbers.len())
        .step_by(stride(numbers.len(), budget))
        .filter(|r| column.validity().get(*r))
        .map(|r| numbers[r])
        .collect();
    Ok(vec![("values".into(), Series::Numbers(sample))])
}

inventory::submit! { Shaper("distribution", shape) }
