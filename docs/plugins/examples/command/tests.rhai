fn test_lowercases_text() {
    let table = table_of(["region"], [["NORTH"], ["South"]]);
    table.tidy();
    expect(table.column("region")[0] == "north", "NORTH becomes north");
}
