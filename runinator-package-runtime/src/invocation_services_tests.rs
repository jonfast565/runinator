use super::*;

#[test]
fn process_environment_uses_the_same_precedence_as_the_invocation() {
    let mut request: ProviderExecutionRequest = serde_json::from_value(serde_json::json!({
        "action_name":"test","action_function":"test","timeout_secs":30,"artifact_dir":"","events_jsonl_path":"",
        "execution_profile":{"profile_id":uuid::Uuid::new_v4(),"revision":1,"root":"/profile","home":"/profile/default",
            "environment":{"HOME":"/profile/explicit","TOKEN":"profile"}},
        "credential_injections":{"environment":{"TOKEN":"credential"}}
    })).unwrap();
    let environment = invocation_environment(&request);
    assert_eq!(environment["HOME"], "/profile/explicit");
    assert_eq!(environment["TOKEN"], "credential");
    request
        .execution_profile
        .as_mut()
        .unwrap()
        .environment
        .remove("HOME");
    assert_eq!(invocation_environment(&request)["HOME"], "/profile/default");
    request
        .credential_injections
        .environment
        .insert("HOME".into(), "/credential-home".into());
    assert_eq!(invocation_environment(&request)["HOME"], "/credential-home");
}
