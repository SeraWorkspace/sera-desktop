#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Numeric,
    Categorical,
    Date,
    Empty,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Numeric, Kind::Categorical, Kind::Date, Kind::Empty];

    pub fn label(self) -> &'static str {
        match self {
            Kind::Numeric => "numeric",
            Kind::Categorical => "categorical",
            Kind::Date => "date",
            Kind::Empty => "empty",
        }
    }

    pub fn from_label(label: &str) -> Option<Kind> {
        Self::ALL.into_iter().find(|kind| kind.label() == label)
    }
}
