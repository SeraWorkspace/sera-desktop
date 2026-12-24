use super::{Edit, Gesture, Part};

const TEXT: &[&str] = &["text"];
const COLOR: &[&str] = &["color"];
const OFFSET: &[&str] = &["dx", "dy"];

inventory::submit! { Part("title", "Title", 0, ".sp-ttl", false) }
inventory::submit! { Part("subtitle", "Subtitle", 1, ".sp-subtitle", false) }
inventory::submit! { Part("x-label", "X axis title", 2, ".sp-xl", false) }
inventory::submit! { Part("y-label", "Y axis title", 3, ".sp-yl", false) }
inventory::submit! { Part("x-axis", "X axis", 4, ".sp-ax-x, .sp-xt", false) }
inventory::submit! { Part("y-axis", "Y axis", 5, ".sp-ax-y, .sp-yt", false) }
inventory::submit! { Part("legend", "Legend", 6, "[data-legend]", false) }
inventory::submit! { Part("annotation", "Annotation", 7, "[data-craft=annotation]", true) }
inventory::submit! { Part("mark", "Mark", 8, "[data-idx]", true) }

inventory::submit! { Edit("title", Gesture::Text, "title", TEXT) }
inventory::submit! { Edit("title", Gesture::Color, "title_color", COLOR) }
inventory::submit! { Edit("title", Gesture::Size, "title_size", &["px"]) }
inventory::submit! { Edit("title", Gesture::Move, "title_offset", OFFSET) }
inventory::submit! { Edit("title", Gesture::Align, "title_offset", OFFSET) }
inventory::submit! { Edit("subtitle", Gesture::Text, "subtitle", TEXT) }
inventory::submit! { Edit("x-label", Gesture::Text, "x_label", TEXT) }
inventory::submit! { Edit("y-label", Gesture::Text, "y_label", TEXT) }
inventory::submit! { Edit("x-axis", Gesture::Angle, "axis_label_angle", &["x_angle"]) }
inventory::submit! { Edit("y-axis", Gesture::Angle, "axis_label_angle", &["y_angle"]) }
inventory::submit! { Edit("legend", Gesture::Side, "legend_position", &["position"]) }
inventory::submit! { Edit("legend", Gesture::Move, "legend_offset", OFFSET) }
inventory::submit! { Edit("annotation", Gesture::Text, "callout", TEXT) }
inventory::submit! { Edit("annotation", Gesture::Color, "callout", COLOR) }
inventory::submit! { Edit("mark", Gesture::Color, "highlight", COLOR) }
inventory::submit! { Edit("mark", Gesture::Text, "callout", &["text", "color"]) }
