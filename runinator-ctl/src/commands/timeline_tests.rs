use super::*;

#[test]
fn lane_depth_stops_at_cycles() {
    let first = Uuid::from_u128(1);
    let second = Uuid::from_u128(2);
    let parents = HashMap::from([(first, second), (second, first)]);
    assert_eq!(lane_depth(first, &parents), 2);
}

#[test]
fn elapsed_uses_compact_terminal_units() {
    let started = DateTime::from_timestamp(1_000, 0);
    let finished = DateTime::from_timestamp(4_661, 0);
    assert_eq!(elapsed(started, finished), "1h01m01s");
}

#[test]
fn short_ids_are_readable_and_stable() {
    assert_eq!(short_id(Uuid::from_u128(0x1234)), "00000000");
}
