use super::Key;

pub struct Lens<'a> {
    pub raw: &'a dyn Fn(Key) -> Option<f64>,
    pub cell: Key,
    pub row_total: Key,
    pub column_total: Key,
    pub grand: Key,
    pub previous: Option<Key>,
}

pub type Relate = fn(&Lens) -> Option<f64>;

pub struct Show(pub &'static str, pub &'static str, pub Relate);

inventory::collect!(Show);

impl Show {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn relate(&self, lens: &Lens) -> Option<f64> {
        (self.2)(lens)
    }
}

pub fn all() -> impl Iterator<Item = &'static Show> {
    inventory::iter::<Show>.into_iter()
}

pub fn find(id: &str) -> Option<&'static Show> {
    all().find(|show| show.id() == id)
}

fn share(part: Option<f64>, whole: Option<f64>) -> Option<f64> {
    match (part, whole) {
        (Some(part), Some(whole)) if whole != 0.0 => Some(part / whole),
        _ => None,
    }
}

fn plain(lens: &Lens) -> Option<f64> {
    (lens.raw)(lens.cell)
}

fn of_row(lens: &Lens) -> Option<f64> {
    share((lens.raw)(lens.cell), (lens.raw)(lens.row_total))
}

fn of_column(lens: &Lens) -> Option<f64> {
    share((lens.raw)(lens.cell), (lens.raw)(lens.column_total))
}

fn of_total(lens: &Lens) -> Option<f64> {
    share((lens.raw)(lens.cell), (lens.raw)(lens.grand))
}

fn from_previous(lens: &Lens) -> Option<f64> {
    let now = (lens.raw)(lens.cell)?;
    let before = (lens.raw)(lens.previous?)?;

    Some(now - before)
}

inventory::submit! { Show("", "Value", plain) }

inventory::submit! { Show("row", "% of row", of_row) }

inventory::submit! { Show("column", "% of column", of_column) }

inventory::submit! { Show("total", "% of total", of_total) }

inventory::submit! { Show("previous", "Difference from previous", from_previous) }
