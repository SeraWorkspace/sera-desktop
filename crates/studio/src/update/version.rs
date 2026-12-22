use std::{cmp::Ordering, fmt};

#[derive(Clone, Debug)]
pub struct Version(pub Vec<u64>, pub Option<String>);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let text = text.split('+').next().unwrap_or_default();
        let (core, pre) = match text.split_once('-') {
            Some((core, pre)) => (core, Some(pre.to_owned())),
            None => (text, None),
        };
        let numbers = core
            .split('.')
            .map(str::parse)
            .collect::<Result<Vec<u64>, _>>()
            .ok()
            .filter(|numbers| !numbers.is_empty())?;
        Some(Self(numbers, pre.filter(|pre| !pre.is_empty())))
    }

    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self(vec![0], None))
    }

    pub fn prerelease(&self) -> bool {
        self.1.is_some() || self.0.first() == Some(&0)
    }

    fn number(&self, at: usize) -> u64 {
        self.0.get(at).copied().unwrap_or_default()
    }
}

fn identifiers(left: &str, right: &str) -> Ordering {
    let pairs = left.split('.').zip(right.split('.'));
    for (a, b) in pairs {
        let order = match (a.parse::<u64>(), b.parse::<u64>()) {
            (Ok(a), Ok(b)) => a.cmp(&b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => a.cmp(b),
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    left.split('.').count().cmp(&right.split('.').count())
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let width = self.0.len().max(other.0.len());
        (0..width)
            .map(|at| self.number(at).cmp(&other.number(at)))
            .find(|order| *order != Ordering::Equal)
            .unwrap_or_else(|| match (&self.1, &other.1) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => identifiers(a, b),
            })
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let core: Vec<String> = self.0.iter().map(u64::to_string).collect();
        write!(f, "{}", core.join("."))?;
        self.1.as_ref().map_or(Ok(()), |pre| write!(f, "-{pre}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    #[test]
    fn orders_versions_the_semver_way() {
        let ordered = [
            "0.1.0",
            "0.2.0-alpha",
            "0.2.0-alpha.1",
            "0.2.0-alpha.beta",
            "0.2.0-beta.2",
            "0.2.0-beta.11",
            "0.2.0-rc.1",
            "0.2.0",
            "v0.10.0",
            "1.0.0",
        ];
        assert!(ordered.windows(2).all(|pair| v(pair[0]) < v(pair[1])));
        assert_eq!(v("1.2"), v("1.2.0+build.5"));
        assert_eq!(v("v1.4.0-rc.2").to_string(), "1.4.0-rc.2");
        assert!(Version::parse("nightly").is_none() && Version::parse("").is_none());
        assert!(
            v("0.3.0").prerelease() && v("2.0.0-rc.1").prerelease() && !v("2.0.0").prerelease()
        );
    }
}
