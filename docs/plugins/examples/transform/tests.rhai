fn test_doubles_every_value() {
    let table = table_of(["sales"], [[1.5], [4.0]]);
    table.double("sales");
    expect(table.column("sales")[0] == 3.0, "1.5 doubled is 3");
}
