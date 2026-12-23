use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crate::script::Fault;

pub const KEPT: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub plugin: String,
    pub function: String,
    pub at: u128,
    pub took: Duration,
    pub line: Option<usize>,
    pub error: Option<String>,
}

static CALLS: Mutex<VecDeque<Call>> = Mutex::new(VecDeque::new());

fn book() -> MutexGuard<'static, VecDeque<Call>> {
    CALLS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub fn record(plugin: &str, function: &str, took: Duration, fault: Option<&Fault>) {
    let call = Call {
        plugin: plugin.to_owned(),
        function: function.to_owned(),
        at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_millis()),
        took,
        line: fault.and_then(|fault| fault.line),
        error: fault.map(|fault| fault.message.clone()),
    };
    let mut book = book();
    book.push_back(call);
    while book.len() > KEPT {
        book.pop_front();
    }
}

pub fn of(plugin: &str) -> Vec<Call> {
    book()
        .iter()
        .filter(|call| call.plugin == plugin)
        .cloned()
        .collect()
}

pub fn forget(plugin: &str) {
    book().retain(|call| call.plugin != plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_plugins_calls_and_their_errors() {
        let fault = Fault {
            index: 0,
            line: Some(4),
            column: None,
            message: "boom".into(),
        };
        record("calls-a", "read", Duration::from_millis(3), None);
        record("calls-a", "write", Duration::from_millis(1), Some(&fault));
        record("calls-b", "read", Duration::ZERO, None);
        let calls = of("calls-a");
        assert_eq!(calls.len(), 2);
        assert_eq!(
            (calls[1].line, calls[1].error.as_deref()),
            (Some(4), Some("boom"))
        );
        forget("calls-a");
        assert!(of("calls-a").is_empty());
        assert_eq!(of("calls-b").len(), 1);
    }
}
