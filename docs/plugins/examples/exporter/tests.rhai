fn test_writes_a_header_line() {
    let text = write(table_of(["region", "sales"], [["North", 2]]));
    expect(text.starts_with("region\tsales"), "the header comes first");
}
