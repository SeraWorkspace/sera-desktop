use crate::store::Kind;

use super::{Family, Role, Shape};

const CATEGORY: Role = Role("labels", &[Kind::Categorical, Kind::Date], true);
const VALUE: Role = Role("values", &[Kind::Numeric], true);
const TIME: Role = Role("x", &[Kind::Date, Kind::Numeric], true);
const X: Role = Role("x", &[Kind::Numeric], true);
const Y: Role = Role("y", &[Kind::Numeric], true);
const Z: Role = Role("z", &[Kind::Numeric], true);
const SIZE: Role = Role("size", &[Kind::Numeric], false);

const DEPTH: i32 = 15;

fn bars(shape: &Shape) -> i32 {
    match (shape.categories, shape.dated) {
        (Some(2..=30), _) => 50,
        (Some(31..=60), _) => 20,
        (Some(_), _) => -30,
        (None, true) => 20,
        (None, false) => 0,
    }
}

fn bars_3d(shape: &Shape) -> i32 {
    bars(shape) - DEPTH
}

fn slices(shape: &Shape) -> i32 {
    match shape.categories {
        Some(2..=6) => 45,
        Some(7..=8) => 10,
        _ => -40,
    }
}

fn trend(shape: &Shape) -> i32 {
    match shape.dated {
        true => 70,
        false => 15,
    }
}

fn points(shape: &Shape) -> i32 {
    40 + 5 * shape.optional as i32
}

fn points_3d(shape: &Shape) -> i32 {
    points(shape) - DEPTH
}

fn spread(shape: &Shape) -> i32 {
    match shape.rows {
        30.. => 30,
        _ => 5,
    }
}

inventory::submit! { Family("bar", "Bar", &[CATEGORY, VALUE], bars) }
inventory::submit! { Family("pie", "Pie", &[CATEGORY, VALUE], slices) }
inventory::submit! { Family("line", "Line", &[TIME, Y], trend) }
inventory::submit! { Family("scatter", "Scatter", &[X, Y, SIZE], points) }
inventory::submit! { Family("histogram", "Histogram", &[VALUE], spread) }
inventory::submit! { Family("scatter_3d", "3D scatter", &[X, Y, Z], points_3d) }
inventory::submit! { Family("bar_3d", "3D bar", &[CATEGORY, VALUE], bars_3d) }
