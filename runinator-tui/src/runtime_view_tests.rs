//! Navigation, scrolling, and host controls in every shared runtime dashboard.
use super::*;
use crate::Dashboard;

fn view(page: RuntimePage) -> RuntimeView {
    RuntimeView {
        nav_focus: false,
        page,
        component_page: 0,
        selected_component: 0,
        log_scroll: 0,
        detail_scroll: 0,
    }
}

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn snapshot() -> DashboardSnapshot {
    let dashboard = Dashboard::default();
    dashboard.register("worker", ["configuration".into()]);
    dashboard.register("execution profiles", ["profile".into()]);
    dashboard.snapshot()
}

#[test]
fn sidebar_and_direct_navigation_reset_detail_scroll() {
    let snapshot = snapshot();
    let mut view = view(RuntimePage::Profiles);
    view.detail_scroll = 40;
    view.nav_focus = true;
    view.handle_key(key(KeyCode::Down), &snapshot, 1);
    assert_eq!(view.page, RuntimePage::Overview);
    assert_eq!(view.detail_scroll, 0);
    view.detail_scroll = 40;
    view.switch_page(RuntimePage::Components);
    assert_eq!(view.detail_scroll, 0);
}

#[test]
fn profile_approval_keys_only_reach_the_host_on_the_profiles_page() {
    let snapshot = snapshot();
    for page in RuntimePage::COMMON {
        let mut view = view(page);
        for character in ['a', 'A', 'r', '[', ']', '1'] {
            assert!(matches!(
                view.handle_key(key(KeyCode::Char(character)), &snapshot, 1),
                RuntimeAction::Continue
            ));
        }
    }
    let mut view = view(RuntimePage::Profiles);
    assert!(matches!(
        view.handle_key(key(KeyCode::Char('a')), &snapshot, 1),
        RuntimeAction::HostKey('a')
    ));
    view.nav_focus = true;
    assert!(matches!(
        view.handle_key(key(KeyCode::Char('r')), &snapshot, 1),
        RuntimeAction::Continue
    ));
}

#[test]
fn component_and_overview_navigation_clamp_and_quit_is_global() {
    let snapshot = snapshot();
    let mut view = view(RuntimePage::Components);
    for _ in 0..10 {
        view.handle_key(key(KeyCode::Down), &snapshot, 3);
    }
    assert_eq!(view.selected_component, 1);
    view.handle_key(key(KeyCode::PageDown), &snapshot, 3);
    assert_eq!(view.detail_scroll, 5);
    view.handle_key(key(KeyCode::Up), &snapshot, 3);
    assert_eq!(view.selected_component, 0);
    assert_eq!(view.detail_scroll, 0);
    view.switch_page(RuntimePage::Overview);
    for _ in 0..10 {
        view.handle_key(key(KeyCode::Down), &snapshot, 3);
    }
    assert_eq!(view.component_page, 2);
    for page in RuntimePage::COMMON
        .into_iter()
        .chain([RuntimePage::Profiles])
    {
        view.switch_page(page);
        view.nav_focus = true;
        assert!(matches!(
            view.handle_key(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
                &snapshot,
                3
            ),
            RuntimeAction::Shutdown
        ));
    }
}
