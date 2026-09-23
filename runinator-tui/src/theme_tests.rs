use super::*;
use ratatui::{Terminal, backend::TestBackend};

#[test]
fn splash_and_resource_dashboard_use_the_shared_black_and_amber_palette() {
    let mut terminal = Terminal::new(TestBackend::new(100, 32)).unwrap();
    terminal
        .draw(|frame| splash::draw(frame, Duration::from_millis(900)))
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert!(
        buffer
            .content()
            .iter()
            .all(|cell| cell.bg == Color::Black || cell.bg == theme::AMBER)
    );
    assert!(
        buffer
            .content()
            .iter()
            .any(|cell| cell.symbol() == "█" && cell.fg == theme::AMBER)
    );
    let dashboard = Dashboard::default();
    let snapshot = dashboard.snapshot();
    terminal
        .draw(|frame| {
            render(
                frame,
                &snapshot,
                &ResourceHistory::default(),
                RuntimeView {
                    nav_focus: false,
                    page: RuntimePage::Overview,
                    component_page: 0,
                    selected_component: 0,
                    log_scroll: 0,
                    detail_scroll: 0,
                },
            )
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    assert!(
        buffer
            .content()
            .iter()
            .all(|cell| cell.bg == Color::Black || cell.bg == theme::AMBER)
    );
    assert!(buffer.content().iter().any(|cell| cell.bg == theme::AMBER));
}
