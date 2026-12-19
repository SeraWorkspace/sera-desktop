#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Numeric,
    Categorical,
    Empty,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Numeric => "numeric",
            Kind::Categorical => "categorical",
            Kind::Empty => "empty",
        }
    }

    pub fn from_label(label: &str) -> Option<Kind> {
        [Kind::Numeric, Kind::Categorical, Kind::Empty]
            .into_iter()
            .find(|kind| kind.label() == label)
    }
}
