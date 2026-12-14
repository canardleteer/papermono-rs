//! Host checks for display coalescing and stale touch handling.

#[allow(dead_code)]
#[path = "../../firmware/embassy-debug/src/ble_pairing.rs"]
mod ble_pairing;

use ble_pairing::{BleCardState, BleFailReason, BlePairStatus};

#[test]
fn quick_disconnect_goes_directly_to_ready_to_pair() {
    let mut card = BleCardState::new();
    card.update(BlePairStatus::Success);
    let revision = card.revision;
    assert!(card.begin_disconnect(revision, 20));
    assert_eq!(card.visible(519), (BlePairStatus::Success, revision));
    assert_eq!(card.disconnected(), Ok(()));
    card.update(BlePairStatus::Advertising);
    assert_eq!(card.visible(520).0, BlePairStatus::Advertising);
}

#[test]
fn slow_disconnect_shows_progress_until_advertising_resumes() {
    let mut card = BleCardState::new();
    card.update(BlePairStatus::Connected);
    assert!(card.begin_disconnect(card.revision, 100));
    assert_eq!(card.visible(599).0, BlePairStatus::Connected);
    assert_eq!(card.visible(600).0, BlePairStatus::Disconnecting);
    card.update(BlePairStatus::Advertising);
    assert_eq!(card.visible(1900).0, BlePairStatus::Advertising);
}

#[test]
fn a_queued_disconnect_only_applies_to_the_link_that_was_painted() {
    let mut card = BleCardState::new();
    card.update(BlePairStatus::Connected);
    let tapped_revision = card.revision;
    assert!(card.begin_disconnect(tapped_revision, 10));
    assert!(!card.accepts_disconnect(tapped_revision));

    card.update(BlePairStatus::Advertising);
    card.update(BlePairStatus::Connected);
    assert!(!card.begin_disconnect(tapped_revision, 20));
    assert!(card.accepts_disconnect(card.revision));
}

#[test]
fn a_remote_drop_during_pin_entry_fails_and_a_local_request_can_close_it() {
    let mut card = BleCardState::new();
    card.update(BlePairStatus::Pairing(42));
    assert_eq!(card.disconnected(), Err(BleFailReason::Timeout));
    assert!(card.begin_disconnect(card.revision, 1));
    assert_eq!(card.disconnected(), Ok(()));
}
