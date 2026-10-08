use super::*;

#[test]
fn labels_preserve_sorted_keys_and_verbatim_values() {
    let labels = BTreeMap::from([("z".into(), "a=b,c".into()), ("a".into(), "".into())]);
    assert_eq!(worker_labels_env(&labels), "a=,z=a=b,c");
    assert_eq!(worker_labels_env(&BTreeMap::new()), "");
}
