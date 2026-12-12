//! Host checks for the firmware's deadline arithmetic and CDC timestamps.

#[path = "../../firmware/embassy-debug/src/timing.rs"]
mod timing;

use timing::{cdc_timestamp, PeriodicDeadline};

#[test]
fn heartbeat_and_banner_are_independently_due_at_startup() {
    let mut heartbeat = PeriodicDeadline::new(1_000, 0);
    let mut banner = PeriodicDeadline::new(10_000, 0);
    assert!(heartbeat.take_due(0));
    assert!(banner.take_due(0));
    assert!(!heartbeat.take_due(0));
    assert!(!banner.take_due(0));
    assert!(!heartbeat.take_due(999));
    assert!(heartbeat.take_due(1_000));
    assert!(!banner.take_due(9_999));
    assert!(banner.take_due(10_000));
}

#[test]
fn overdue_sensor_polls_coalesce_and_resume_at_the_next_deadline() {
    let mut imu_poll = PeriodicDeadline::new(250, 250);
    assert!(!imu_poll.take_due(249));
    assert!(imu_poll.take_due(250));
    assert!(imu_poll.take_due(1_875));
    assert!(!imu_poll.take_due(1_875));
    assert!(!imu_poll.take_due(1_999));
    assert!(imu_poll.take_due(2_000));
}

#[test]
fn clock_and_cdc_field_limits_are_independent() {
    let last_cdc_value = u64::from(u32::MAX);
    assert_eq!(cdc_timestamp(last_cdc_value - 1), u32::MAX - 1);
    assert_eq!(cdc_timestamp(last_cdc_value), u32::MAX);
    assert_eq!(cdc_timestamp(last_cdc_value + 1), u32::MAX);

    let mut deadline = PeriodicDeadline::new(250, 0);
    assert!(deadline.take_due(last_cdc_value + 1));
    assert!(deadline.take_due(last_cdc_value + 251));
    assert!(deadline.take_due(u64::MAX));
    assert!(!deadline.take_due(u64::MAX));
}
