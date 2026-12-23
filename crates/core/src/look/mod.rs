use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq, Hash)]
#[serde(default)]
pub struct Look {
    pub style: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decimals: Option<u8>,
    pub grouping: bool,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub currency: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub locale: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pattern: String,
}

pub type Excel = fn(&Look) -> String;

pub struct Style(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub bool,
    pub Excel,
);

inventory::collect!(Style);

impl Style {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn dated(&self) -> bool {
        self.3
    }

    pub fn all() -> Vec<&'static Style> {
        let mut all: Vec<_> = inventory::iter::<Style>.into_iter().collect();
        all.sort_by_key(|s| s.2);
        all
    }

    pub fn find(id: &str) -> Option<&'static Style> {
        inventory::iter::<Style>.into_iter().find(|s| s.id() == id)
    }
}

impl Look {
    pub fn style(&self) -> Option<&'static Style> {
        Style::find(&self.style)
    }

    pub fn excel(&self) -> Option<String> {
        self.style().map(|style| (style.4)(self))
    }

    pub fn valid(&self) -> Result<(), String> {
        let style = self
            .style()
            .ok_or_else(|| format!("no column format named {}", self.style))?;
        if self.decimals.is_some_and(|d| d > 10) {
            return Err("use at most 10 decimals".into());
        }
        if style.id() == "currency" && !valid_currency(&self.currency) {
            return Err(format!(
                "{} is not a currency code such as EUR or USD",
                self.currency
            ));
        }
        Ok(())
    }
}

fn valid_currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}

fn digits(look: &Look, fallback: u8) -> String {
    let places = look.decimals.unwrap_or(fallback);
    let whole = match look.grouping {
        true => "#,##0",
        false => "0",
    };
    match places {
        0 => whole.to_owned(),
        n => format!("{whole}.{}", "0".repeat(n as usize)),
    }
}

fn symbol(code: &str) -> String {
    match code {
        "EUR" => "€".into(),
        "USD" => "$".into(),
        "GBP" => "£".into(),
        "JPY" => "¥".into(),
        code => code.into(),
    }
}

fn pattern(look: &Look, fallback: &str) -> String {
    let wanted = match look.pattern.is_empty() {
        true => fallback,
        false => look.pattern.as_str(),
    };
    wanted
        .replace("MMMM", "mmmm")
        .replace("MMM", "mmm")
        .replace("MM", "mm")
        .replace("HH", "hh")
}

inventory::submit! { Style("number", "Number", 0, false, |l| digits(l, 2)) }
inventory::submit! { Style("integer", "Whole number", 1, false, |l| digits(&Look { decimals: Some(0), ..l.clone() }, 0)) }
inventory::submit! { Style("percent", "Percent", 2, false, |l| format!("{}%", digits(l, 1))) }
inventory::submit! { Style("currency", "Currency", 3, false, |l| format!("{}\\ \"{}\"", digits(l, 2), symbol(&l.currency))) }
inventory::submit! { Style("scientific", "Scientific", 4, false, |l| format!("{}E+00", digits(&Look { grouping: false, ..l.clone() }, 2))) }
inventory::submit! { Style("date", "Date", 5, true, |l| pattern(l, "yyyy-MM-dd")) }
inventory::submit! { Style("datetime", "Date and time", 6, true, |l| pattern(l, "yyyy-MM-dd HH:mm")) }

#[cfg(test)]
mod tests {
    use super::*;

    fn look(style: &str) -> Look {
        Look {
            style: style.into(),
            grouping: true,
            ..Look::default()
        }
    }

    #[test]
    fn styles_are_unique_and_ordered() {
        let ids: Vec<_> = Style::all().iter().map(|s| s.id()).collect();
        assert_eq!(
            ids,
            [
                "number",
                "integer",
                "percent",
                "currency",
                "scientific",
                "date",
                "datetime"
            ]
        );
    }

    #[test]
    fn maps_each_style_to_an_excel_number_format() {
        assert_eq!(look("number").excel().unwrap(), "#,##0.00");
        assert_eq!(look("integer").excel().unwrap(), "#,##0");
        assert_eq!(look("percent").excel().unwrap(), "#,##0.0%");
        let euros = Look {
            currency: "EUR".into(),
            decimals: Some(0),
            ..look("currency")
        };
        assert_eq!(euros.excel().unwrap(), "#,##0\\ \"€\"");
        assert_eq!(look("scientific").excel().unwrap(), "0.00E+00");
        assert_eq!(look("date").excel().unwrap(), "yyyy-mm-dd");
        let french = Look {
            pattern: "dd/MM/yyyy".into(),
            ..look("date")
        };
        assert_eq!(french.excel().unwrap(), "dd/mm/yyyy");
        assert_eq!(look("datetime").excel().unwrap(), "yyyy-mm-dd hh:mm");
    }

    #[test]
    fn checks_styles_decimals_and_currencies() {
        assert!(look("number").valid().is_ok());
        assert!(look("nope").valid().is_err());
        assert!(Look {
            decimals: Some(11),
            ..look("number")
        }
        .valid()
        .is_err());
        assert!(look("currency").valid().is_err());
        assert!(Look {
            currency: "USD".into(),
            ..look("currency")
        }
        .valid()
        .is_ok());
        let round: Look = serde_json::from_str(r#"{"style":"percent","decimals":1}"#).unwrap();
        assert_eq!(round.decimals, Some(1));
        assert!(!round.grouping);
    }
}
