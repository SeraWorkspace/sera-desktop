fn write(table) {
    let names = table.columns;
    let out = "";
    for name in names { out += name + "\t"; }
    out += "\n";
    for row in 0..table.rows {
        for name in names { out += `${table.column(name)[row]}` + "\t"; }
        out += "\n";
    }
    out
}
