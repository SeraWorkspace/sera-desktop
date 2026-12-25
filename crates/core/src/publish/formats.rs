use super::{Format, Single, Site};

const MEGABYTE: u64 = 1024 * 1024;

inventory::submit! { Format("file", "One HTML file", 0, 10 * MEGABYTE, &Single) }
inventory::submit! { Format("site", "A site folder", 1, 40 * MEGABYTE, &Site) }
