use serde_json::Value;

use super::cron::Cron;

pub type Build = fn(&Value) -> Result<String, String>;

pub struct Cadence(
    pub &'static str,
    pub &'static str,
    pub u8,
    pub &'static [&'static str],
    pub Build,
);

inventory::collect!(Cadence);

impl Cadence {
    pub fn id(&self) -> &'static str {
        self.0
    }

    pub fn title(&self) -> &'static str {
        self.1
    }

    pub fn fields(&self) -> &'static [&'static str] {
        self.3
    }

    pub fn build(&self, params: &Value) -> Result<Cron, String> {
        Cron::parse(&(self.4)(params)?)
    }
}

pub fn all() -> Vec<&'static Cadence> {
    let mut cadences: Vec<_> = inventory::iter::<Cadence>.into_iter().collect();

    cadences.sort_by_key(|c| (c.2, c.0));
    cadences
}

pub fn find(id: &str) -> Option<&'static Cadence> {
    inventory::iter::<Cadence>.into_iter().find(|c| c.0 == id)
}

fn whole(params: &Value, key: &str, low: u64, high: u64) -> Result<u64, String> {
    let value = params[key]
        .as_u64()
        .or_else(|| {
            params[key]
                .as_str()
                .and_then(|text| text.trim().parse().ok())
        })
        .ok_or_else(|| format!("{key} is missing"))?;

    match (low..=high).contains(&value) {
        true => Ok(value),
        false => Err(format!("{key} must be between {low} and {high}")),
    }
}

fn time(params: &Value) -> Result<(u64, u64), String> {
    let text = params["time"].as_str().unwrap_or("").trim();
    let (hour, minute) = text
        .split_once(':')
        .ok_or_else(|| format!("{text} is not a time such as 07:30"))?;

    let read = |part: &str, high: u64| {
        part.parse::<u64>()
            .ok()
            .filter(|value| *value <= high)
            .ok_or_else(|| format!("{text} is not a time such as 07:30"))
    };

    Ok((read(hour, 23)?, read(minute, 59)?))
}

fn hourly(params: &Value) -> Result<String, String> {
    Ok(format!("{} * * * *", whole(params, "minute", 0, 59)?))
}

fn daily(params: &Value) -> Result<String, String> {
    let (hour, minute) = time(params)?;

    Ok(format!("{minute} {hour} * * *"))
}

fn weekdays(params: &Value) -> Result<String, String> {
    let (hour, minute) = time(params)?;

    Ok(format!("{minute} {hour} * * 1-5"))
}

fn weekly(params: &Value) -> Result<String, String> {
    let (hour, minute) = time(params)?;
    let weekday = whole(params, "weekday", 0, 6)?;

    Ok(format!("{minute} {hour} * * {weekday}"))
}

fn monthly(params: &Value) -> Result<String, String> {
    let (hour, minute) = time(params)?;
    let day = whole(params, "day", 1, 28)?;

    Ok(format!("{minute} {hour} {day} * *"))
}

fn custom(params: &Value) -> Result<String, String> {
    params["cron"]
        .as_str()
        .map(str::to_owned)
        .ok_or_else(|| "cron is missing".to_owned())
}

inventory::submit! { Cadence("hourly", "Every hour", 0, &["minute"], hourly) }
inventory::submit! { Cadence("daily", "Every day", 1, &["time"], daily) }
inventory::submit! { Cadence("weekdays", "Every weekday", 2, &["time"], weekdays) }
inventory::submit! { Cadence("weekly", "Every week", 3, &["weekday", "time"], weekly) }
inventory::submit! { Cadence("monthly", "Every month", 4, &["day", "time"], monthly) }
inventory::submit! { Cadence("custom", "Custom (cron)", 5, &["cron"], custom) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cron(id: &str, params: Value) -> Result<String, String> {
        find(id)
            .unwrap()
            .build(&params)
            .map(|c| c.text().to_owned())
    }

    #[test]
    fn every_cadence_is_registered_in_order() {
        let ids: Vec<_> = all().iter().map(|c| c.id()).collect();

        assert_eq!(
            ids,
            ["hourly", "daily", "weekdays", "weekly", "monthly", "custom"]
        );
        assert!(all().iter().all(|c| !c.fields().is_empty()));
    }

    #[test]
    fn builds_a_cron_line_from_the_form() {
        assert_eq!(cron("hourly", json!({ "minute": 5 })).unwrap(), "5 * * * *");
        assert_eq!(
            cron("daily", json!({ "time": "07:30" })).unwrap(),
            "30 7 * * *"
        );
        assert_eq!(
            cron("weekdays", json!({ "time": "08:00" })).unwrap(),
            "0 8 * * 1-5"
        );
        assert_eq!(
            cron("weekly", json!({ "time": "09:15", "weekday": "1" })).unwrap(),
            "15 9 * * 1"
        );
        assert_eq!(
            cron("monthly", json!({ "time": "06:00", "day": 1 })).unwrap(),
            "0 6 1 * *"
        );
        assert_eq!(
            cron("custom", json!({ "cron": "*/10 * * * *" })).unwrap(),
            "*/10 * * * *"
        );
    }

    #[test]
    fn refuses_bad_fields() {
        assert!(cron("daily", json!({ "time": "25:00" })).is_err());
        assert!(cron("monthly", json!({ "time": "06:00", "day": 31 })).is_err());
        assert!(cron("hourly", json!({})).unwrap_err().contains("minute"));
        assert!(cron("custom", json!({ "cron": "nope" })).is_err());
    }
}
