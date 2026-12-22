fn read(text) {
    let delimiter = setting("delimiter");
    if delimiter == "" { delimiter = "|"; }
    let rows = [];
    for line in text.split("\n") {
        let line = line;
        line.trim();
        if line != "" { rows.push(line.split(delimiter)); }
    }
    let names = rows.remove(0);
    table_of(names, rows)
}

fn zscore(name) {
    let values = this.column(name);
    let n = values.len();
    let mean = values.reduce(|sum, v| sum + v, 0.0) / n;
    let spread = values.reduce(|sum, v| sum + (v - mean) * (v - mean), 0.0) / n;
    let deviation = spread.sqrt();
    this.map(name, |v| (v - mean) / deviation);
}

fn tidy() {
    for name in this.columns { this.lower(name); }
}

fn markdown(table) {
    let names = table.columns;
    let columns = [];
    for name in names { columns.push(table.column(name)); }
    let out = "|";
    for name in names { out += ` ${name} |`; }
    out += "\n|";
    for name in names { out += " --- |"; }
    out += "\n";
    for row in 0..table.rows {
        out += "|";
        for values in columns { out += ` ${values[row]} |`; }
        out += "\n";
    }
    out
}
