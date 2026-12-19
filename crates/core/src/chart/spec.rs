use super::Family;

pub struct ChartSpec {
    pub family: &'static Family,
    pub bindings: Vec<(&'static str, String)>,
}

impl ChartSpec {
    pub fn new(family: &'static Family, bindings: Vec<(&'static str, String)>) -> Self {
        Self { family, bindings }
    }

    pub fn column(&self, role: &str) -> Option<&str> {
        self.bindings
            .iter()
            .find(|(r, _)| *r == role)
            .map(|(_, c)| c.as_str())
    }

    pub fn describe(&self) -> String {
        self.bindings
            .iter()
            .map(|(role, column)| format!("{role}={column}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}
