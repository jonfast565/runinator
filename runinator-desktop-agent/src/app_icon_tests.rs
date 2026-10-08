use super::{TrayColor, status_rgba};

fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let index = ((y * width + x) * 4) as usize;
    rgba[index..index + 4].try_into().unwrap()
}

#[test]
fn status_icons_have_distinct_backgrounds_and_transparent_corners() {
    let mut samples = Vec::new();
    for status in [
        TrayColor::Idle,
        TrayColor::Connecting,
        TrayColor::Connected,
        TrayColor::Reconnecting,
        TrayColor::Disconnected,
    ] {
        let (rgba, width, height) = status_rgba(status);
        assert_eq!((width, height), (512, 512));
        assert_eq!(pixel(&rgba, width, 0, 0)[3], 0);
        assert_eq!(pixel(&rgba, width, width / 2, height / 2)[3], 255);
        samples.push(pixel(&rgba, width, 80, 80));
    }

    samples.sort_unstable();
    samples.dedup();
    assert_eq!(samples.len(), 5);
}
