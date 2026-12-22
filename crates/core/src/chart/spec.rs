use super::{Family, Variant};

pub struct ChartSpec<'a> {
    pub family: &'a Family,
    pub variant: &'a Variant,
    pub bindings: Vec<(String, String)>,
    pub score: i32,
}

impl<'a> ChartSpec<'a> {
    pub fn column(&self, param: &str) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(p, _)| p == param)
            .map(|(_, c)| c.as_str())
    }

    pub fn describe(&self) -> String {
        self.bindings
            .iter()
            .map(|(param, column)| format!("{param}={column}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
