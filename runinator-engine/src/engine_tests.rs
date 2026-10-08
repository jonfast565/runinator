use super::EngineConfig;

#[test]
fn ingress_concurrency_defaults_to_a_bounded_parallel_limit() {
    assert_eq!(EngineConfig::default().max_concurrent_ingress, 16);
    assert_eq!(
        EngineConfig {
            max_concurrent_ingress: 0,
            ..Default::default()
        }
        .normalized()
        .max_concurrent_ingress,
        1
    );
}
