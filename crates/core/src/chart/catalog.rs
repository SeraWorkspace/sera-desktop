use crate::store::Kind;

use super::{Family, Role};

const CATEGORY: Role = Role("labels", &[Kind::Categorical, Kind::Date], true);
const VALUE: Role = Role("values", &[Kind::Numeric], true);
const TIME: Role = Role("x", &[Kind::Date, Kind::Numeric], true);
const X: Role = Role("x", &[Kind::Numeric], true);
const Y: Role = Role("y", &[Kind::Numeric], true);
const Z: Role = Role("z", &[Kind::Numeric], true);
const SIZE: Role = Role("size", &[Kind::Numeric], false);

inventory::submit! { Family("bar", "Bar", &[CATEGORY, VALUE]) }
inventory::submit! { Family("pie", "Pie", &[CATEGORY, VALUE]) }
inventory::submit! { Family("line", "Line", &[TIME, Y]) }
inventory::submit! { Family("scatter", "Scatter", &[X, Y, SIZE]) }
inventory::submit! { Family("histogram", "Histogram", &[VALUE]) }
inventory::submit! { Family("scatter_3d", "3D scatter", &[X, Y, Z]) }
inventory::submit! { Family("bar_3d", "3D bar", &[CATEGORY, VALUE]) }
