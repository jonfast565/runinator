//! provider hover ranges and argument identifier scanning.

use super::*;

#[test]
fn bare_and_qualified_provider_hover_share_metadata() {
    for count in [0, 1, 2] {
        let provider = ProviderMetadata {
            name: "demo".into(),
            actions: (0..count)
                .map(|index| ActionMetadata::new(format!("run{index}"), "run"))
                .collect(),
            metadata: Default::default(),
        };
        let providers = [provider];
        let bare = bare_symbol_hover(
            WordAt {
                text: "DEMO",
                start: 4,
                end: 8,
            },
            &CompletionContext::default(),
            &providers,
        )
        .unwrap();
        let qualified = action_hover(
            Cursor::new("DEMO.run", 2),
            WordAt {
                text: "DEMO",
                start: 0,
                end: 4,
            },
            &providers,
            &CompletionContext::default(),
        )
        .unwrap();
        assert_eq!((bare.range_start_byte, bare.range_end_byte), (4, 8));
        assert_eq!(
            (qualified.range_start_byte, qualified.range_end_byte),
            (0, 4)
        );
        assert_eq!(bare.title, "demo");
        assert_eq!(
            bare.detail,
            Some(format!(
                "{count} action{}",
                if count == 1 { "" } else { "s" }
            ))
        );
        assert_eq!(bare.detail, qualified.detail);
        assert_eq!(bare.documentation, qualified.documentation);
    }
}

#[test]
fn argument_call_scanning_preserves_single_segment_provider_contract() {
    for (source, expected) in [
        (
            "demo-provider.run-action (",
            Some(("demo-provider", "run-action")),
        ),
        (
            "packages.image_tools.resize(",
            Some(("image_tools", "resize")),
        ),
        ("demo.(", None),
        ("demo.run + (", None),
        ("(demo.run(", Some(("demo", "run"))),
    ] {
        assert_eq!(
            call_name_before(source, source.len() - 1),
            expected,
            "{source}"
        );
    }
}
