use super::Sample;

inventory::submit! {
    Sample(
        "retail_sales",
        "Retail sales",
        "Monthly revenue, units and margin by region and channel",
        include_str!("../../samples/retail_sales.csv"),
    )
}

inventory::submit! {
    Sample(
        "flower_measurements",
        "Flower measurements",
        "Sepal and petal sizes of three species",
        include_str!("../../samples/flower_measurements.csv"),
    )
}

inventory::submit! {
    Sample(
        "server_latency",
        "Server latency",
        "Twelve hours of requests, latency percentiles, CPU and memory",
        include_str!("../../samples/server_latency.csv"),
    )
}
