use crate::store::Kind;

use super::{Family, Need, Role, Score, Shape};

const CATEGORY: Role = Role("labels", &[Kind::Categorical, Kind::Date], Need::Required);
const VALUE: Role = Role("values", &[Kind::Numeric], Need::Required);
const TIME: Role = Role("x", &[Kind::Date, Kind::Numeric], Need::Required);
const X: Role = Role("x", &[Kind::Numeric], Need::Required);
const Y: Role = Role("y", &[Kind::Numeric], Need::Required);
const Z: Role = Role("z", &[Kind::Numeric], Need::Required);
const SIZE: Role = Role("size", &[Kind::Numeric], Need::Optional);
const COLOR: Role = Role("color", &[Kind::Categorical, Kind::Numeric], Need::Manual);
const GROUP: Role = Role("group", &[Kind::Categorical], Need::Manual);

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

fn spread(shape: &Shape) -> i32 {
    match shape.rows {
        30.. => 30,
        _ => 5,
    }
}

inventory::submit! { Family("bar", "Bar", "category", &[CATEGORY, VALUE, GROUP], Score(bars, 0)) }
inventory::submit! { Family("pie", "Pie", "category", &[CATEGORY, VALUE], Score(slices, 0)) }
inventory::submit! { Family("line", "Line", "series", &[TIME, Y, GROUP], Score(trend, 0)) }
inventory::submit! { Family("scatter", "Scatter", "points", &[X, Y, SIZE, COLOR], Score(points, 0)) }
inventory::submit! { Family("histogram", "Histogram", "distribution", &[VALUE], Score(spread, 0)) }
inventory::submit! { Family("scatter_3d", "3D scatter", "points", &[X, Y, Z], Score(points, -DEPTH)) }
inventory::submit! { Family("bar_3d", "3D bar", "category", &[CATEGORY, VALUE], Score(bars, -DEPTH)) }
inventory::submit! { Family("area", "Area", "series", &[TIME, Y], Score(trend, -10)) }
inventory::submit! { Family("pulse", "Pulse", "series", &[TIME, Y], Score(trend, -20)) }
inventory::submit! { Family("lollipop", "Lollipop", "category", &[CATEGORY, VALUE], Score(bars, -10)) }
inventory::submit! { Family("treemap", "Treemap", "category", &[CATEGORY, VALUE], Score(bars, -20)) }
inventory::submit! { Family("waterfall", "Waterfall", "category", &[CATEGORY, VALUE], Score(bars, -25)) }
inventory::submit! { Family("funnel", "Funnel", "category", &[CATEGORY, VALUE], Score(bars, -30)) }
inventory::submit! { Family("kde", "Density", "distribution", &[VALUE], Score(spread, -5)) }
inventory::submit! { Family("hexbin", "Hexbin", "points", &[X, Y], Score(points, -10)) }
inventory::submit! { Family("line_3d", "3D line", "series", &[TIME, Y], Score(trend, -DEPTH)) }
inventory::submit! { Family("area3d", "3D area", "series", &[TIME, Y], Score(trend, -DEPTH - 10)) }
inventory::submit! { Family("pie3d", "3D pie", "category", &[CATEGORY, VALUE], Score(slices, -DEPTH)) }
inventory::submit! { Family("lollipop3d", "3D lollipop", "category", &[CATEGORY, VALUE], Score(bars, -DEPTH - 10)) }
inventory::submit! { Family("treemap3d", "3D treemap", "category", &[CATEGORY, VALUE], Score(bars, -DEPTH - 20)) }
inventory::submit! { Family("waterfall3d", "3D waterfall", "category", &[CATEGORY, VALUE], Score(bars, -DEPTH - 25)) }
inventory::submit! { Family("funnel3d", "3D funnel", "category", &[CATEGORY, VALUE], Score(bars, -DEPTH - 30)) }
inventory::submit! { Family("histogram3d", "3D histogram", "distribution", &[VALUE], Score(spread, -DEPTH)) }
inventory::submit! { Family("kde3d", "3D density", "distribution", &[VALUE], Score(spread, -DEPTH - 5)) }
inventory::submit! { Family("hexbin3d", "3D hexbin", "points", &[X, Y], Score(points, -DEPTH - 10)) }
