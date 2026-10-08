//! terminal protocol boundaries and interaction events.

use super::*;

fn content(events: &[ProviderExecutionEvent]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            ProviderExecutionEvent::Chunk { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .collect()
}

#[test]
fn markers_survive_arbitrary_read_boundaries_and_are_not_rendered() {
    let required = input_required_marker("password", "Enter password").unwrap();
    let accepted = input_accepted_marker("password").unwrap();
    let wire = format!("before{required}prompt{accepted}after");
    let mut parser = TerminalProtocolParser::default();
    let mut events = Vec::new();
    for chunk in wire.as_bytes().chunks(3) {
        events.extend(parser.push(chunk));
    }
    events.extend(parser.finish());

    assert_eq!(content(&events), "beforepromptafter");
    let interactions = events
        .iter()
        .filter_map(|event| match event {
            ProviderExecutionEvent::TerminalInteraction { interaction } => Some(interaction),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(interactions.len(), 2);
    assert_eq!(interactions[0].sequence, 1);
    assert_eq!(
        interactions[0].state,
        TerminalInteractionState::InputRequired
    );
    assert_eq!(interactions[0].prompt.as_deref(), Some("Enter password"));
    assert_eq!(interactions[1].sequence, 2);
    assert_eq!(
        interactions[1].state,
        TerminalInteractionState::InputAccepted
    );
}

#[test]
fn unrelated_osc_sequences_pass_through() {
    let bytes = b"a\x1b]0;window title\x07b";
    let mut parser = TerminalProtocolParser::default();
    let mut events = parser.push(bytes);
    events.extend(parser.finish());
    assert_eq!(content(&events).as_bytes(), bytes);
}

#[test]
fn mismatched_acceptance_is_visible_and_does_not_emit_state() {
    let required = input_required_marker("one", "First").unwrap();
    let accepted = input_accepted_marker("two").unwrap();
    let mut parser = TerminalProtocolParser::default();
    let events = parser.push(format!("{required}{accepted}").as_bytes());
    assert!(content(&events).contains("inactive request two"));
    assert_eq!(
        events
            .iter()
            .filter(|event| matches!(event, ProviderExecutionEvent::TerminalInteraction { .. }))
            .count(),
        1
    );
}
