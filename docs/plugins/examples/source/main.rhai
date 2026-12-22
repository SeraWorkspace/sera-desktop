fn read(text) {
    let rows = [];
    for line in text.split("\n") {
        let line = line;
        line.trim();
        if line != "" { rows.push(line.split(";")); }
    }
    let names = rows.remove(0);
    table_of(names, rows)
}
