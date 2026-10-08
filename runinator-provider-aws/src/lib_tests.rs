use super::*;
use runinator_models::types::RuninatorType;

#[test]
fn dynamo_choices_are_published_as_enums() {
    let metadata = AwsProvider.metadata();
    let action = metadata
        .actions
        .iter()
        .find(|action| action.function_name == "dynamo_dump")
        .expect("dynamo_dump action metadata");

    for (name, expected) in [
        (
            "query_type",
            vec![json!("query").into(), json!("partiql").into()],
        ),
        ("format", vec![json!("excel").into(), json!("csv").into()]),
    ] {
        let parameter = action
            .parameters
            .iter()
            .find(|parameter| parameter.name == name)
            .unwrap_or_else(|| panic!("{name} parameter metadata"));
        assert_eq!(parameter.ty, RuninatorType::Enum(expected));
    }
}
