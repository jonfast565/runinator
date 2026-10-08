use super::*;

#[test]
fn profile_configuration_round_trips() {
    let request = ExecutionProfilePutRequest {
        name: "github-default".into(),
        description: "GitHub CLI session".into(),
        credential_scopes: vec!["github".into(), "copilot".into()],
        collection: ExecutionProfileCollectionSpec {
            version: 1,
            probe: Some(ExecutionProfileCommand {
                argv: vec!["gh".into(), "auth".into(), "status".into()],
                interactive: false,
                environment: BTreeMap::from([(
                    "GH_CONFIG_DIR".into(),
                    "~/.runinator/execution-profiles/github".into(),
                )]),
            }),
            refresh: None,
            sources: vec![ExecutionProfileSource::Directory {
                path: "~/.config/gh".into(),
                glob: "*.yml".into(),
                target: ".config/gh".into(),
            }],
        },
        exposure: ExecutionProfileExposureSpec {
            version: 1,
            home_overlay: true,
            environment: BTreeMap::from([(
                "GH_CONFIG_DIR".into(),
                "${PROFILE_HOME}/.config/gh".into(),
            )]),
        },
        enabled: true,
    };
    let encoded = serde_json::to_value(&request).unwrap();
    assert_eq!(
        serde_json::from_value::<ExecutionProfilePutRequest>(encoded).unwrap(),
        request
    );
}

#[test]
fn collection_command_environment_names_are_portable() {
    let mut request = ExecutionProfilePutRequest {
        name: "fixture".into(),
        description: String::new(),
        credential_scopes: vec!["fixture".into()],
        collection: ExecutionProfileCollectionSpec {
            version: 1,
            probe: Some(ExecutionProfileCommand {
                argv: vec!["fixture".into()],
                interactive: false,
                environment: BTreeMap::from([("NOT-PORTABLE".into(), "value".into())]),
            }),
            refresh: None,
            sources: vec![ExecutionProfileSource::File {
                path: "~/.fixture".into(),
                target: ".fixture".into(),
            }],
        },
        exposure: ExecutionProfileExposureSpec::default(),
        enabled: true,
    };

    assert!(request.validate().is_err());
    request.collection.probe.as_mut().unwrap().environment =
        BTreeMap::from([("FIXTURE_HOME".into(), "~/.fixture".into())]);
    assert!(request.validate().is_ok());
}

#[test]
fn exposure_rejects_uncontrolled_substitutions() {
    assert!(validate_environment_template("${PROFILE_HOME}/.aws").is_ok());
    assert!(validate_environment_template("${HOME}/.aws").is_err());
    assert!(runinator_platform::validation::validate_relative_path("../credentials").is_err());
    assert!(runinator_platform::validation::validate_relative_path(".aws/config").is_ok());
}

#[test]
fn binding_rejects_pre_047_shape() {
    let id = Uuid::new_v4();
    let binding = serde_json::from_value::<ExecutionProfileBinding>(serde_json::json!({
        "id": id,
        "name": "github-default"
    }));
    assert!(binding.is_err());
}
