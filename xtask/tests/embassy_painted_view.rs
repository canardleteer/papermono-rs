//! The UI records the view that supplied SPI2, even if state changes during BUSY.

#[path = "../../firmware/embassy-debug/src/painted.rs"]
mod painted;

use painted::PaintedView;

#[test]
fn repeated_requests_only_paint_once_after_busy_completes() {
    let mut display = PaintedView::new();
    assert!(display.begin(&"ready"));
    display.complete("ready");
    assert!(!display.begin(&"ready"));
    assert!(!display.begin(&"ready"));
}

#[test]
fn a_change_during_busy_still_requests_its_own_frame() {
    let mut display = PaintedView::new();
    let mut requested = ("Bluetooth", "connected");
    let captured = requested;
    assert!(display.begin(&captured));
    requested.1 = "ready";
    display.complete(captured);
    assert!(display.begin(&requested));
    display.complete(requested);
    assert!(!display.begin(&requested));
}

#[test]
fn failure_or_wake_requires_a_frame_even_when_glass_looks_unchanged() {
    let mut display = PaintedView::new();
    display.complete("tones");
    assert!(display.begin(&"legend"));
    assert!(display.begin(&"tones"));
    display.complete("tones");
    display.invalidate();
    assert!(display.begin(&"tones"));
}
