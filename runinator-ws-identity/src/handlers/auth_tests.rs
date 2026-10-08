//! identity response serialization and agent enrollment authorization.
use super::*;
use std::collections::BTreeMap;

fn labels(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect()
}

// a token minted without `--label` used to reject every desktop agent, because the agent always
// advertises identity labels it will not let anyone override.
#[test]
fn a_token_granting_nothing_still_admits_the_forced_desktop_identity() {
    let presented = labels(&[("pool", "desktop"), ("runner", "desktop")]);
    assert_eq!(ungranted_label(&presented, &BTreeMap::new()), None);
}

#[test]
fn an_operator_chosen_label_still_needs_an_explicit_grant() {
    let presented = labels(&[("pool", "desktop"), ("zone", "onprem")]);
    let refused = ungranted_label(&presented, &BTreeMap::new()).expect("zone was never granted");
    assert_eq!(refused.0.as_str(), "zone");
}

#[test]
fn a_granted_label_is_admitted() {
    let presented = labels(&[("zone", "onprem")]);
    let granted = labels(&[("zone", "onprem")]);
    assert_eq!(ungranted_label(&presented, &granted), None);
}

#[test]
fn a_granted_key_does_not_admit_a_different_value() {
    let presented = labels(&[("zone", "eu")]);
    let granted = labels(&[("zone", "onprem")]);
    let refused = ungranted_label(&presented, &granted).expect("eu is not the granted zone");
    assert_eq!(refused.0.as_str(), "zone");
}

// the identity exemption is the exact pair, not the key: otherwise a token holder could claim the
// production pool and receive work routed to it.
#[test]
fn the_identity_exemption_does_not_extend_to_another_pool() {
    let presented = labels(&[("pool", "production")]);
    let refused =
        ungranted_label(&presented, &BTreeMap::new()).expect("only pool=desktop is forced");
    assert_eq!(refused.0.as_str(), "pool");
    assert_eq!(refused.1.as_str(), "production");
}

#[test]
fn list_response_preserves_filtered_order_and_envelope() {
    let values = [3, 1, 2];
    let (status, Json(response)) = ok_list(values.iter().filter(|value| **value != 1));
    assert_eq!(status, StatusCode::OK);
    let ApiResponse::JsonList(values) = response else {
        panic!("expected a JSON list response");
    };
    assert_eq!(
        values,
        vec![
            Value::from(serde_json::json!(3)),
            Value::from(serde_json::json!(2))
        ]
    );

    let (status, Json(response)) = ok_list(&[] as &[i32]);
    assert_eq!(status, StatusCode::OK);
    assert!(matches!(response, ApiResponse::JsonList(values) if values.is_empty()));
}

#[test]
fn list_response_stops_at_the_first_serialization_error() {
    struct Item<'a> {
        visits: &'a std::cell::RefCell<Vec<u8>>,
        id: u8,
    }

    impl Serialize for Item<'_> {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            self.visits.borrow_mut().push(self.id);
            if self.id == 2 {
                return Err(serde::ser::Error::custom("cannot serialize item"));
            }
            serializer.serialize_u8(self.id)
        }
    }

    let visits = std::cell::RefCell::new(Vec::new());
    let items = [1, 2, 3].map(|id| Item {
        visits: &visits,
        id,
    });
    let (status, Json(response)) = ok_list(&items);
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let ApiResponse::ApiError(error) = response else {
        panic!("expected an API error response");
    };
    assert_eq!(error.message, "cannot serialize item");
    assert_eq!(*visits.borrow(), vec![1, 2]);
}
