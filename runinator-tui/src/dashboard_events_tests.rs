use super::*;
use runinator_observability::runtime_events::{RuntimeEvent, RuntimeEventSink};

#[test]
fn engine_telemetry_is_projected_into_the_dashboard() {
    let dashboard = Dashboard::default();
    dashboard.handle(RuntimeEvent::Register {
        component: "engine",
        details: vec!["durable".into()],
    });
    dashboard.handle(RuntimeEvent::Activity {
        component: "engine",
        what: "settling".into(),
        expected: Some(Duration::from_secs(1)),
    });
    dashboard.handle(RuntimeEvent::Counter {
        component: "engine",
        name: "results",
        amount: 2,
    });
    dashboard.handle(RuntimeEvent::Counter {
        component: "engine",
        name: "results",
        amount: 3,
    });
    dashboard.handle(RuntimeEvent::Gauge {
        component: "engine",
        name: "queue",
        value: 4,
    });
    let components = dashboard.components.read().unwrap();
    let engine = &components["engine"];
    assert_eq!(engine.details, ["durable"]);
    assert_eq!(engine.activity, "settling");
    assert!(engine.expected_done.is_some());
    assert_eq!(engine.counters["results"], 5);
    assert_eq!(engine.gauges["queue"], 4);
}
