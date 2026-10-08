use std::time::Duration;

#[derive(Debug, Clone, PartialEq)]
pub enum RuntimeEvent {
    Register {
        component: &'static str,
        details: Vec<String>,
    },
    Activity {
        component: &'static str,
        what: String,
        expected: Option<Duration>,
    },
    Counter {
        component: &'static str,
        name: &'static str,
        amount: u64,
    },
    Gauge {
        component: &'static str,
        name: &'static str,
        value: i64,
    },
}
