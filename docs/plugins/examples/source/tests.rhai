fn test_reads_the_header_and_every_row() {
    let table = read("region;sales\nNorth;2\nSouth;5\n");
    expect(table.rows == 2, "two rows");
    expect(table.columns[1] == "sales", "the second column is sales");
}
