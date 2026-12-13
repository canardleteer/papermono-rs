//! Eight-card interactive UI state machine and navigation controller.
//!
//! # Architecture & Navigation Model
//! This module coordinates the high-level interactive user experience:
//!
//! - **Eleven-Card Finite State Machine**: Cycles sequentially through the UI scenes:
//!   `Splash` ↔ `LoraScan` ↔ `Lora` ↔ `Nfc` ↔ `WifiAp` ↔ `WifiSurvey` ↔ `Bluetooth` ↔ `Legend` ↔ `Shapes` ↔ `Tones` ↔ `Targets`.
//! - **Physical Button Controls**:
//!   - `BUTTON A` (`GPIO2`): Short press (release edge) switches to previous card.
//!     Long press (>2 s) triggers low-power sleep; long press (~1 s) triggers an
//!     audio recording / tone test when the `mic` feature is enabled.
//!   - `BUTTON B` (`GPIO3`): Short press (release edge) advances to the next card.
//!     During sleep, holding either `BUTTON A` or `BUTTON B` for 1 s wakes the device.
//!   - After each paint, `wait_nav` waits until both buttons are high before arming
//!     edges (holds through slow Shapes paint must not eat the next card).
//! - **Touch Gutter Gesture**:
//!   - Swiping along the far-right edge of the screen dynamically adjusts the display
//!     frontlight LED brightness via PWM without advancing cards.
//! - **Automatic Telemetry Refresh**:
//!   - When stationary on the `Legend` card, the UI automatically refreshes the display
//!     every 60 seconds with updated battery state-of-charge, voltage, and USB power status.
//! - **Dynamic Bluetooth Pairing Refresh**:
//!   - When stationary on the `Bluetooth` card, any pairing state transition (e.g. phone
//!     connection, passkey display, pairing success, or failure) immediately triggers a fast
//!     monochromatic refresh to update the PIN and status on screen.
//! - **Interactive On-Screen Touch Buttons**:
//!   - On `WifiSurvey`, tapping `[ START SURVEY ]` / `[ STOP SURVEY ]` triggers or halts 2.4 GHz channel scanning.
//!   - On `WifiAp`, tapping `[ START HOTSPOT ]` / `[ STOP HOTSPOT ]` activates or disables the WPA2-Personal AP.
//! - **Dynamic Wi-Fi Telemetry Refresh**:
//!   - When stationary on `WifiSurvey` or `WifiAp`, any state transition (scan completion, client connection,
//!     or HTTP GET request) immediately triggers a fast refresh to update the display.
//! - **IMU page rotation** (`orient` feature): BMI270 dominant-axis classify (sticky-rs
//!   policy) remaps the current card into portrait/landscape page space. Face-up /
//!   face-down keep the last in-plane page. Lamp gutter stays physical USB-down.
//! - **Bounded monochrome redraws**: status updates, orientation remaps and
//!   navigation share [`display::mono_full_due`]. After ten OTP partials,
//!   the next monochrome redraw uses `MonoFull`, including same-card telemetry.
//! - **Zero Heap Allocation**: Framebuffers are statically allocated using
//!   [`static_cell::ConstStaticCell`], eliminating heap usage while retaining 480×800
//!   framebuffers in BSS memory.

use embassy_futures::select::{select, Either};
use embassy_time::{Duration, Instant, Timer};
#[cfg(feature = "sleep")]
use esp_hal::gpio::{Event, WakeupConfig};
use esp_hal::gpio::{Flex, Input};
use esp_hal::rtc_cntl::sleep::LowPower;
#[cfg(feature = "sleep")]
use esp_hal::rtc_cntl::sleep::RtcSleepConfig;
use m5stack_papermono_lite::display::{self, PageRotation};
#[cfg(feature = "orient")]
use m5stack_papermono_lite::imu;
use papermono_log::{Edge, Scene, BUTTON_HOLD_PCM_MS};
use static_cell::ConstStaticCell;

use crate::cdc;
use crate::draw;
use crate::ioe::SysI2c;
use crate::panel::{Panel, PanelError};
use crate::share;
use crate::targets::{self, WalkEnd};
use crate::timing::cdc_timestamp;
#[cfg(feature = "orient")]
use crate::timing::PeriodicDeadline;
use crate::touch_bus::{self, LampSlide, VolumeSlide};

/// Framebuffer container holding dual 1bpp planes for 4-gray rendering.
pub(crate) struct Planes {
    bw: [u8; display::PLANE_BYTES],
    red: [u8; display::PLANE_BYTES],
}

/// Statically allocated framebuffers in BSS.
static PLANES: ConstStaticCell<Planes> = ConstStaticCell::new(Planes {
    bw: [0u8; display::PLANE_BYTES],
    red: [0u8; display::PLANE_BYTES],
});

/// Lend the static panel framebuffers to startup, then to the sole UI worker.
pub(crate) fn take_planes() -> &'static mut Planes {
    PLANES.take()
}

/// Navigation intent decoded from button presses or auto-refresh timer.
enum Nav {
    /// Navigate to previous card.
    Prev,
    /// Navigate to next card.
    Next,
    /// Auto-refresh the current card with live telemetry.
    Refresh,
    /// Enter low-power sleep mode.
    #[cfg(feature = "sleep")]
    Sleep,
}

/// Button and touch polling interval (10 ms) for high-responsiveness gesture tracking.
const NAV_POLL_MS: u32 = 10;

/// Automatic refresh interval for the Legend card (60 seconds) to update live battery telemetry.
const LEGEND_AUTO_REFRESH_MS: u32 = 60_000;

/// IMU poll period while waiting on a card (sticky-rs uses 250 ms).
#[cfg(feature = "orient")]
const IMU_POLL_MS: u32 = 250;

/// How often to print `imu pose=` while holding still (sticky-rs uses 5 s).
#[cfg(feature = "orient")]
const IMU_REPORT_MS: u32 = 5_000;

/// Consecutive IMU polls that must agree on a new page before remapping.
///
/// Avoids a one-sample chatter (hand torque on a button press) from stealing
/// the next card edge as an orientation refresh.
#[cfg(feature = "orient")]
const IMU_STABLE_POLLS: u8 = 3;

/// Button A hold duration (2 seconds) to trigger sleep.
#[cfg(feature = "sleep")]
const BUTTON_HOLD_SLEEP_MS: u32 = 2_000;

/// Main asynchronous UI worker task driving card transitions and user interaction.
#[embassy_executor::task]
pub async fn run(
    mut i2c: SysI2c,
    display: (Panel, &'static mut Planes),
    #[allow(unused_mut)] mut btn_a: Input<'static>,
    #[allow(unused_mut)] mut btn_b: Input<'static>,
    mut tp: Flex<'static>,
    busy: Input<'static>,
    mut lpwr: LowPower<'static>,
) {
    #[cfg(not(feature = "sleep"))]
    let _ = &mut lpwr;

    let (mut panel, planes) = display;
    let has_radios = crate::board::model().has_radios();
    let mut scene = Scene::Splash;
    if !has_radios && scene.is_c153_only() {
        scene = Scene::Splash;
    }
    let mut rotation = PageRotation::Portrait0;
    let mut lamp = LampSlide::new();
    let mut vol = VolumeSlide::new();

    #[cfg(feature = "orient")]
    {
        let _ = imu::soft_reset(&mut i2c);
        Timer::after(Duration::from_millis(30)).await;
        let _ = imu::disable_adv_power_save(&mut i2c);
        Timer::after(Duration::from_millis(1)).await;
        match imu::load_config(&mut i2c) {
            Ok(()) => cdc::imu("cfg-ok", 0, 0, 0),
            Err(_) => cdc::imu("cfg-fail", 0, 0, 0),
        }
        Timer::after(Duration::from_millis(50)).await;
        let status = imu::read_internal_status(&mut i2c).unwrap_or(0);
        cdc::imu("status", i16::from(status), 0, 0);
        let _ = imu::enable_accel_sampling(&mut i2c);
        Timer::after(Duration::from_millis(20)).await;
        // Seed rotation from the first readable sample when possible.
        if let Ok(sample) = imu::read_accel(&mut i2c) {
            if let Some(pose) = imu::classify(sample.x, sample.y, sample.z) {
                cdc::imu(pose.as_str(), sample.x, sample.y, sample.z);
                if let Some(page) = pose.page_rotation() {
                    rotation = page;
                }
            } else {
                cdc::imu("none", sample.x, sample.y, sample.z);
            }
        }
    }

    #[cfg(feature = "bench")]
    {
        // Show live pairing status and the generated passkey during the
        // bounded co-existence check. All paints use the same OTP budget.
        let mut painted_rev = None;
        while crate::bench::active() {
            let rev = crate::radio::state_rev();
            if painted_rev != Some(rev) {
                let _ = paint(
                    &mut i2c,
                    &mut panel,
                    &busy,
                    Scene::Bluetooth,
                    planes,
                    rotation,
                )
                .await;
                painted_rev = Some(rev);
            }
            Timer::after(Duration::from_millis(NAV_POLL_MS.into())).await;
        }
    }

    loop {
        let mut pending_nav: Option<Nav> = None;
        let drawn_revs = paint_with_buttons(
            &mut i2c,
            &mut panel,
            &busy,
            scene,
            planes,
            rotation,
            &btn_a,
            &btn_b,
            &mut pending_nav,
        )
        .await;
        // An unfinished frame leaves the buttons available but disables hit
        // testing against stale glass. Targets also require a white baseline.
        let drawn_revs = drawn_revs.ok();
        if scene == Scene::Targets && drawn_revs.is_some() && pending_nav.is_none() {
            match targets::walk(&mut i2c, &mut panel, &btn_a, &btn_b, &tp, &busy).await {
                WalkEnd::Done | WalkEnd::PaintFailed => {}
                WalkEnd::AbortPrev => pending_nav = Some(Nav::Prev),
                WalkEnd::AbortNext => pending_nav = Some(Nav::Next),
            }
        }

        let ctx = NavContext {
            scene,
            ble_watch_rev: drawn_revs
                .as_ref()
                .filter(|_| scene == Scene::Bluetooth)
                .map(|revs| revs.ble),
            wifi_watch_rev: drawn_revs
                .as_ref()
                .filter(|_| matches!(scene, Scene::WifiSurvey | Scene::WifiAp))
                .map(|revs| revs.wifi),
            card_painted: drawn_revs.is_some(),
            rotation,
        };
        let nav = if let Some(pending) = pending_nav {
            pending
        } else {
            let Some(nav) = wait_nav(
                &mut i2c,
                &mut panel,
                &busy,
                planes,
                &btn_a,
                &btn_b,
                &mut tp,
                &mut lamp,
                &mut vol,
                ctx,
                &mut rotation,
            )
            .await
            else {
                continue;
            };
            nav
        };

        #[cfg(feature = "radio")]
        if matches!(nav, Nav::Prev | Nav::Next)
            && scene == Scene::WifiSurvey
            && crate::radio::wifi_mode() == crate::radio::WifiMode::SurveyScanning
        {
            crate::radio::send_wifi_cmd(crate::radio::WifiCommand::StopSurvey);
        }
        match nav {
            Nav::Prev => scene = scene.prev_for_model(has_radios),
            Nav::Next => scene = scene.next_for_model(has_radios),
            Nav::Refresh => {}
            #[cfg(feature = "sleep")]
            Nav::Sleep => {
                enter_sleep(
                    &mut i2c, &mut panel, &busy, planes, &mut btn_a, &mut btn_b, &mut lpwr,
                    rotation,
                )
                .await;
            }
        }
    }
}

/// Contextual configuration and dynamic telemetry watch revisions for card navigation polling.
struct NavContext {
    scene: Scene,
    ble_watch_rev: Option<u32>,
    wifi_watch_rev: Option<u32>,
    /// Enables on-screen actions after a confirmed paint of this scene.
    card_painted: bool,
    /// Current in-plane page used for touch hit-testing.
    rotation: PageRotation,
}

/// State revision snapshot observed before rendering begins, tracking asynchronous radio events.
struct DrawnRevs {
    ble: u32,
    wifi: u32,
}

/// Renders a card onto framebuffers and executes e-paper refresh while concurrently
/// monitoring BUTTON A and BUTTON B so navigation presses during paint are not dropped.
#[allow(clippy::too_many_arguments)]
async fn paint_with_buttons(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    scene: Scene,
    planes: &mut Planes,
    rotation: PageRotation,
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    pending_nav: &mut Option<Nav>,
) -> Result<DrawnRevs, PanelError> {
    match select(
        paint(i2c, panel, busy, scene, planes, rotation),
        monitor_buttons_during_paint(btn_a, btn_b, pending_nav),
    )
    .await
    {
        Either::First(revs) => revs,
        Either::Second(_) => unreachable!(),
    }
}

/// Continuously samples tactile buttons during lengthy e-paper refreshes, capturing
/// clicks into `pending_nav` and providing instant audible key-click feedback.
async fn monitor_buttons_during_paint(
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    pending_nav: &mut Option<Nav>,
) -> ! {
    let mut prev_a = btn_a.is_high();
    let mut prev_b = btn_b.is_high();
    let mut a_down: Option<Instant> = None;
    let mut a_held = false;
    let started = Instant::now();
    loop {
        Timer::after(Duration::from_millis(NAV_POLL_MS.into())).await;
        let sampled_at = Instant::now();
        let now_a = btn_a.is_high();
        let now_b = btn_b.is_high();
        share::BTN_A.store(now_a, core::sync::atomic::Ordering::Relaxed);
        share::BTN_B.store(now_b, core::sync::atomic::Ordering::Relaxed);

        if now_a != prev_a || now_b != prev_b {
            cdc::edge(&Edge {
                t_ms: cdc_timestamp(sampled_at.duration_since(started).as_millis()),
                btn_a: (now_a != prev_a).then_some((prev_a, now_a)),
                btn_b: (now_b != prev_b).then_some((prev_b, now_b)),
            });
        }

        // Detect BUTTON A long press for sleep
        if prev_a && !now_a {
            a_down = Some(sampled_at);
            a_held = false;
        }
        if let Some(start) = a_down {
            if !now_a {
                let duration = sampled_at.duration_since(start);
                #[cfg(feature = "sleep")]
                if duration >= Duration::from_millis(BUTTON_HOLD_SLEEP_MS.into())
                    && pending_nav.is_none()
                {
                    *pending_nav = Some(Nav::Sleep);
                }
                if !a_held && duration >= Duration::from_millis(BUTTON_HOLD_PCM_MS.into()) {
                    #[cfg(feature = "mic")]
                    crate::mic::ask_tone();
                    a_held = true;
                }
            }
        }
        // Short press BUTTON A on release
        if !prev_a && now_a {
            let held = a_held;
            a_down = None;
            a_held = false;
            prev_a = now_a;
            if !held && pending_nav.is_none() {
                crate::beep::click();
                *pending_nav = Some(Nav::Prev);
            }
        } else {
            prev_a = now_a;
        }

        // BUTTON B down-press (falling edge) triggers immediate key-click and queues next card
        if prev_b && !now_b && pending_nav.is_none() {
            crate::beep::click();
            *pending_nav = Some(Nav::Next);
        }
        prev_b = now_b;
    }
}

/// Renders a card into framebuffers and triggers an e-paper refresh waveform.
///
/// Returns the BLE and Wi-Fi state revisions observed before rendering began, allowing
/// caller tasks to detect if asynchronous radio events arrived during the panel refresh.
///
/// The mono path enforces the shared ten-partial budget for every redraw,
/// including same-card telemetry and orientation changes. Panel SPI2 and
/// system-I2C EPD_RST sequencing remain in [`Panel::paint_mono_fast`], whose
/// cooperative waits let the executor poll the button-monitoring future.
async fn paint(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    scene: Scene,
    planes: &mut Planes,
    rotation: PageRotation,
) -> Result<DrawnRevs, PanelError> {
    let ble_rev = crate::radio::state_rev();
    let wifi_rev = crate::radio::wifi_state_rev();
    share::store_scene(scene);
    cdc::scene(scene);
    if scene == Scene::Targets {
        panel.enter_mono(i2c, busy).await?;
        return Ok(DrawnRevs {
            ble: ble_rev,
            wifi: wifi_rev,
        });
    }
    let charge = if scene == Scene::Legend {
        Some(touch_bus::refresh_battery(i2c))
    } else {
        touch_bus::last_charge()
    };
    if let Some(us) = draw::render(scene, &mut planes.bw, &mut planes.red, charge, rotation) {
        cdc::snowflake(us);
    }
    if scene.uses_gray() {
        panel.paint_gray(i2c, &planes.bw, &planes.red, busy).await?;
    } else {
        panel
            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
            .await?;
    }
    Ok(DrawnRevs {
        ble: ble_rev,
        wifi: wifi_rev,
    })
}

/// Waits for tactile button presses, right-edge touch slider gestures, auto-refresh timeouts, BLE/Wi-Fi state changes, or on-screen touch buttons.
///
/// # Parameters
/// - `i2c`: System I2C bus driver for sampling the FT6336G capacitive touch controller.
/// - `btn_a`: Input pin driver for Button A (`GPIO2` / UP).
/// - `btn_b`: Input pin driver for Button B (`GPIO3` / DOWN).
/// - `tp`: Touch interrupt line (`GPIO4` / `TOUCH_INT`).
/// - `lamp`: Frontlight slider tracker updating M5PM1 PWM0 duty from capacitive Y coordinates.
/// - `vol`: Buzzer volume slider tracker updating LEDC duty cycle from capacitive Y coordinates.
/// - `ctx`: Polling context holding scene and watched telemetry revisions.
///
/// # Returns
/// - `Some(Nav::Prev)` on short press of Button A (release edge).
/// - `Some(Nav::Next)` on press of Button B (falling edge).
/// - `Some(Nav::Sleep)` on 2-second hold of Button A (when `sleep` feature is active).
/// - `Some(Nav::Refresh)` on auto-refresh timeout, BLE/Wi-Fi status revision change,
///   stable orientation change, or touch button toggle.
#[allow(clippy::too_many_arguments)]
async fn wait_nav(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    tp: &mut Flex<'static>,
    lamp: &mut LampSlide,
    vol: &mut VolumeSlide,
    mut ctx: NavContext,
    #[cfg_attr(not(feature = "orient"), allow(unused_variables))] rotation: &mut PageRotation,
) -> Option<Nav> {
    let mut prev_a = btn_a.is_high();
    let mut prev_b = btn_b.is_high();
    let mut a_down: Option<Instant> = None;
    let mut a_held = false;
    let started = Instant::now();
    let legend_refresh_at = (ctx.scene == Scene::Legend)
        .then(|| started + Duration::from_millis(LEGEND_AUTO_REFRESH_MS.into()));
    let mut button_touch_down = false;
    #[cfg(feature = "orient")]
    let mut imu_poll = PeriodicDeadline::new(IMU_POLL_MS, IMU_POLL_MS);
    #[cfg(feature = "orient")]
    let mut imu_report = PeriodicDeadline::new(IMU_REPORT_MS, IMU_REPORT_MS);
    #[cfg(feature = "orient")]
    let mut pending_page: Option<PageRotation> = None;
    #[cfg(feature = "orient")]
    let mut pending_count = 0_u8;
    loop {
        let sampled_at = Instant::now();
        let now_a = btn_a.is_high();
        let now_b = btn_b.is_high();
        share::BTN_A.store(now_a, core::sync::atomic::Ordering::Relaxed);
        share::BTN_B.store(now_b, core::sync::atomic::Ordering::Relaxed);
        share::TP.store(tp.is_high(), core::sync::atomic::Ordering::Relaxed);

        if now_a != prev_a || now_b != prev_b {
            cdc::edge(&Edge {
                t_ms: cdc_timestamp(sampled_at.duration_since(started).as_millis()),
                btn_a: (now_a != prev_a).then_some((prev_a, now_a)),
                btn_b: (now_b != prev_b).then_some((prev_b, now_b)),
            });
        }

        // Detect BUTTON A long press for audio test or sleep.
        if prev_a && !now_a {
            a_down = Some(sampled_at);
            a_held = false;
        }
        if let Some(start) = a_down {
            if !now_a {
                let duration = sampled_at.duration_since(start);
                #[cfg(feature = "sleep")]
                if duration >= Duration::from_millis(BUTTON_HOLD_SLEEP_MS.into()) {
                    return Some(Nav::Sleep);
                }
                if !a_held && duration >= Duration::from_millis(BUTTON_HOLD_PCM_MS.into()) {
                    #[cfg(feature = "mic")]
                    crate::mic::ask_tone();
                    a_held = true;
                }
            }
        }
        // Short press BUTTON A / B on release so a hold through paint cannot
        // leave the next wait armed on a stuck low and eat the first press.
        if !prev_a && now_a {
            let held = a_held;
            a_down = None;
            a_held = false;
            prev_a = now_a;
            if !held {
                crate::beep::click();
                return Some(Nav::Prev);
            }
        } else {
            prev_a = now_a;
        }

        if prev_b && !now_b {
            crate::beep::click();
            return Some(Nav::Next);
        }
        prev_b = now_b;

        // Poll touch digitizer for edge sliders and on-screen buttons.
        let int_high = tp.is_high();
        let sample = touch_bus::read_points(i2c, int_high, true);
        if sample.n >= 1 {
            cdc::touch(&sample);
        }
        if ctx.scene != Scene::Targets {
            let _ = lamp.feed(i2c, &sample, ctx.rotation);
            let _ = vol.feed(&sample, ctx.rotation);
        }

        // Wi-Fi action button is laid out in page space; map physical touch → page.
        if sample.n >= 1 {
            if ctx.card_painted && !button_touch_down {
                button_touch_down = true;
                let is_hit = display::framebuffer_to_page(sample.x, sample.y, ctx.rotation)
                    .is_some_and(|(px, py)| draw::wifi_action_hit(px, py, ctx.rotation));

                if is_hit {
                    let can_trigger = match ctx.scene {
                        Scene::WifiSurvey => {
                            let mode = crate::radio::wifi_mode();
                            mode != crate::radio::WifiMode::SurveyStarting
                                && mode != crate::radio::WifiMode::SurveyStopping
                        }
                        Scene::WifiAp => {
                            let ap = crate::radio::wifi_ap_status();
                            ap.state != crate::radio::HotspotState::Starting
                                && ap.state != crate::radio::HotspotState::Stopping
                        }
                        _ => false,
                    };

                    if can_trigger {
                        crate::beep::click();

                        // 1. Immediately highlight button box on glass:
                        let (bx, by, bw, bh) = draw::wifi_action_rect(ctx.rotation);
                        draw::invert_page_rect(
                            &mut planes.bw,
                            &mut planes.red,
                            bx,
                            by,
                            bw,
                            bh,
                            ctx.rotation,
                        );
                        if panel
                            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                            .await
                            .is_err()
                        {
                            ctx.card_painted = false;
                            continue;
                        }

                        // 2. Dispatch backend action (which transitions to Starting/Stopping):
                        match ctx.scene {
                            Scene::WifiSurvey => {
                                let mode = crate::radio::wifi_mode();
                                if mode == crate::radio::WifiMode::SurveyScanning {
                                    crate::radio::send_wifi_cmd(
                                        crate::radio::WifiCommand::StopSurvey,
                                    );
                                } else {
                                    crate::radio::send_wifi_cmd(
                                        crate::radio::WifiCommand::StartSurvey,
                                    );
                                }
                                return Some(Nav::Refresh);
                            }
                            Scene::WifiAp => {
                                let ap_status = crate::radio::wifi_ap_status();
                                if ap_status.state == crate::radio::HotspotState::Active {
                                    crate::radio::send_wifi_cmd(
                                        crate::radio::WifiCommand::StopHotspot,
                                    );
                                } else {
                                    crate::radio::send_wifi_cmd(
                                        crate::radio::WifiCommand::StartHotspot,
                                    );
                                }
                                return Some(Nav::Refresh);
                            }
                            _ => {}
                        }
                    }
                }

                if ctx.scene == Scene::Nfc {
                    let is_nfc_hit = display::framebuffer_to_page(sample.x, sample.y, ctx.rotation)
                        .is_some_and(|(px, py)| draw::nfc_action_hit(px, py, ctx.rotation));

                    if is_nfc_hit {
                        crate::beep::click();

                        // 1. Immediately highlight button box on glass:
                        let (bx, by, bw, bh) = draw::nfc_action_rect(ctx.rotation);
                        draw::invert_page_rect(
                            &mut planes.bw,
                            &mut planes.red,
                            bx,
                            by,
                            bw,
                            bh,
                            ctx.rotation,
                        );
                        if panel
                            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                            .await
                            .is_err()
                        {
                            ctx.card_painted = false;
                            continue;
                        }

                        // 2. Perform bounded ISO14443-A poll:
                        let maybe_tag = crate::nfc::poll_iso14443a(i2c).await;
                        if let Some((_card, _app)) = maybe_tag {
                            crate::beep::click();
                            #[cfg(feature = "c153")]
                            {
                                let sample = papermono_log::NfcTagSample {
                                    atqa: (_card.atqa[0] as u16) | ((_card.atqa[1] as u16) << 8),
                                    sak: _card.sak,
                                    uid_len: _card.uid_len as u8,
                                    uid_first: _card.uid[0],
                                    uid_last: _card.uid[_card.uid_len.saturating_sub(1)],
                                };
                                crate::cdc::nfc_tag(&sample);
                                if let Some(app_sample) = _app.to_log_sample() {
                                    crate::cdc::nfc_app(&app_sample);
                                }
                            }
                        }
                        return Some(Nav::Refresh);
                    }
                }

                if ctx.scene == Scene::Lora {
                    let maybe_page = display::framebuffer_to_page(sample.x, sample.y, ctx.rotation);
                    let is_tx_hit = maybe_page
                        .is_some_and(|(px, py)| draw::lora_tx_btn_hit(px, py, ctx.rotation));
                    let is_rx_hit = maybe_page
                        .is_some_and(|(px, py)| draw::lora_rx_btn_hit(px, py, ctx.rotation));

                    if is_tx_hit {
                        crate::beep::click();

                        // 1. Immediately highlight TX button box on glass:
                        let (bx, by, bw, bh) = draw::lora_tx_btn_rect(ctx.rotation);
                        draw::invert_page_rect(
                            &mut planes.bw,
                            &mut planes.red,
                            bx,
                            by,
                            bw,
                            bh,
                            ctx.rotation,
                        );
                        if panel
                            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                            .await
                            .is_err()
                        {
                            ctx.card_painted = false;
                            continue;
                        }

                        // 2. Perform safe single-burst transmission:
                        if let Some(sample) = crate::lora::transmit_ping(i2c).await {
                            crate::beep::click();
                            crate::cdc::lora_tx(&sample);
                        }
                        return Some(Nav::Refresh);
                    } else if is_rx_hit {
                        crate::beep::click();

                        // Show the listening label before the radio session starts.
                        let target_freq = crate::lora::current_sniffer_freq_hz();
                        draw::draw_lora(
                            &mut planes.bw,
                            &mut planes.red,
                            ctx.rotation,
                            crate::lora::LoraCardState::Listening {
                                freq_khz: target_freq / 1_000,
                            },
                        );
                        if panel
                            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                            .await
                            .is_err()
                        {
                            ctx.card_painted = false;
                            continue;
                        }

                        // 2. Perform up to 60s sniffer window (aborted by touch or buttons):
                        match crate::lora::listen_rx(i2c, btn_a, btn_b, tp).await {
                            Ok(Some(sample)) => {
                                crate::beep::click();
                                crate::cdc::lora_rx(&sample);
                            }
                            Ok(None) => {}
                            Err(_) => {}
                        }
                        return Some(Nav::Refresh);
                    }
                }

                #[cfg(feature = "c153")]
                if ctx.scene == Scene::LoraScan {
                    let maybe_page = display::framebuffer_to_page(sample.x, sample.y, ctx.rotation);
                    let hit_scan = maybe_page
                        .is_some_and(|(px, py)| draw::lora_scan_action_hit(px, py, ctx.rotation));

                    if hit_scan {
                        crate::beep::click();

                        // 1. Immediately indicate active scan state and render [ STOP SCAN ]:
                        crate::lora::set_scanning(true);
                        draw::render(
                            ctx.scene,
                            &mut planes.bw,
                            &mut planes.red,
                            None,
                            ctx.rotation,
                        );
                        if panel
                            .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                            .await
                            .is_err()
                        {
                            crate::lora::set_scanning(false);
                            ctx.card_painted = false;
                            continue;
                        }

                        // Debounce initial tap:
                        for _ in 0..20 {
                            if tp.is_high() {
                                break;
                            }
                            Timer::after(Duration::from_millis(20)).await;
                        }

                        // The scanner takes over this UI task between channel
                        // polls, so latch a short GPIO4 touch edge while the
                        // screen still shows [ STOP SCAN ].
                        let touch_irq = crate::lora::arm_touch_stop(tp);

                        // Run continuous scan sweeps across the 104 channels:
                        while crate::lora::run_scan_sweep(i2c, btn_a, btn_b, &touch_irq, true).await
                        {
                            draw::render(
                                ctx.scene,
                                &mut planes.bw,
                                &mut planes.red,
                                None,
                                ctx.rotation,
                            );
                            if panel
                                .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                                .await
                                .is_err()
                                || btn_a.is_low()
                                || btn_b.is_low()
                                || touch_irq.is_low()
                                || touch_irq.is_interrupt_set()
                            {
                                break;
                            }
                        }

                        drop(touch_irq);

                        crate::lora::set_scanning(false);

                        // Debounce stop tap:
                        for _ in 0..20 {
                            if tp.is_high() {
                                break;
                            }
                            Timer::after(Duration::from_millis(20)).await;
                        }

                        return Some(Nav::Refresh);
                    }
                }
            }
        } else if sample.n == 0 {
            button_touch_down = false;
        }

        // Radio / orientation refresh after buttons so a same-tick edge wins.
        if let Some(rev) = ctx.ble_watch_rev {
            if crate::radio::state_rev() != rev {
                return Some(Nav::Refresh);
            }
        }
        if let Some(rev) = ctx.wifi_watch_rev {
            if crate::radio::wifi_state_rev() != rev {
                return Some(Nav::Refresh);
            }
        }

        #[cfg(feature = "orient")]
        {
            let elapsed_ms = Instant::now().duration_since(started).as_millis();
            if imu_poll.take_due(elapsed_ms) {
                if let Ok(sample) = imu::read_accel(i2c) {
                    let pose = imu::classify(sample.x, sample.y, sample.z);
                    let pose_token = pose.map_or("none", imu::Orientation::as_str);
                    if imu_report.take_due(elapsed_ms) {
                        cdc::imu(pose_token, sample.x, sample.y, sample.z);
                    }
                    if let Some(page) = pose.and_then(imu::Orientation::page_rotation) {
                        if page != *rotation {
                            if pending_page == Some(page) {
                                pending_count = pending_count.saturating_add(1);
                            } else {
                                pending_page = Some(page);
                                pending_count = 1;
                            }
                            if pending_count >= IMU_STABLE_POLLS {
                                cdc::imu(pose_token, sample.x, sample.y, sample.z);
                                *rotation = page;
                                return Some(Nav::Refresh);
                            }
                        } else {
                            pending_page = None;
                            pending_count = 0;
                        }
                    }
                }
            }
        }

        if legend_refresh_at.is_some_and(|deadline| Instant::now() >= deadline) {
            return Some(Nav::Refresh);
        }
        Timer::after(Duration::from_millis(NAV_POLL_MS.into())).await;
    }
}

/// Installs the ESP32-S3 CPU retention DMA buffer once before the UI starts.
///
/// The buffer lives in zeroed, bootloader-reclaimed internal RAM and is
/// owned by the HAL for the rest of the boot. If the HAL rejects it, report
/// the error on CDC and return the driver for ordinary Button A light sleep.
#[cfg(feature = "sleep-cpu-powerdown")]
pub(crate) fn install_cpu_retention(lpwr: &mut LowPower<'static>) -> bool {
    use esp_hal::rtc_cntl::CpuRetentionStorage;

    /// Storage reachable by the ESP32-S3's CPU retention DMA during light sleep.
    #[esp_hal::ram(reclaimed, unstable(zeroed))]
    static CPU_RETENTION: CpuRetentionStorage = CpuRetentionStorage::new();

    if let Err(error) = lpwr.install_cpu_retention_memory(CPU_RETENTION.take()) {
        esp_println::println!(
            "{}: sleep_cpu_retention error={error}",
            papermono_log::LOG_PREFIX
        );
        return false;
    }
    true
}

/// Exercise the normal gray and monochrome paint paths before entering the
/// same sleep notice and lamp sequence as the Button A interaction.
/// The RTC bench is blocked if the sleep notice cannot complete on GPIO18.
#[cfg(feature = "bench")]
pub(crate) async fn bench_panel(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    lpwr: &mut LowPower<'static>,
    planes: &mut Planes,
) {
    use crate::bench;

    let rotation = PageRotation::Portrait0;
    for scene in [Scene::Splash, Scene::Shapes, Scene::Tones] {
        let started = Instant::now();
        let result = paint(i2c, panel, busy, scene, planes, rotation)
            .await
            .map(|_| ());
        bench::panel_paint(scene.as_str(), started, &result);
    }
    let started = Instant::now();
    let notice = paint_sleep_notice(i2c, panel, busy, planes, rotation).await;
    bench::panel_paint("sleep_notice", started, &notice);
    if notice.is_err() {
        bench::record(format_args!(
            "phase=sleep result=blocked reason=panel_paint"
        ));
        install_cpu_retention(lpwr);
        return;
    }

    let saved_duty = dim_for_sleep(i2c);
    bench::lamp(i2c, "sleep");
    bench::sleep_trials(lpwr, "off").await;
    if install_cpu_retention(lpwr) {
        bench::sleep_trials(lpwr, "installed").await;
    } else {
        bench::record(format_args!(
            "phase=sleep result=blocked reason=retention_install"
        ));
    }
    restore_after_sleep(i2c, saved_duty);
    bench::lamp(i2c, "restored");
}

/// Draw the sleep notice with the shared monochrome baseline and BUSY checks.
#[cfg(feature = "sleep")]
async fn paint_sleep_notice(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    rotation: PageRotation,
) -> Result<(), PanelError> {
    draw::draw_sleeping(&mut planes.bw, &mut planes.red, rotation);
    panel
        .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
        .await
}

/// Preserve the desired M5PM1 PWM0 duty, then turn off the lamp and red LED.
#[cfg(feature = "sleep")]
fn dim_for_sleep(i2c: &mut SysI2c) -> u16 {
    let saved_duty =
        touch_bus::last_lamp().unwrap_or(m5stack_papermono_lite::pmic::FRONTLIGHT_DUTY);
    touch_bus::apply_lamp(i2c, 0);
    touch_bus::apply_red_led(i2c, false);
    saved_duty
}

/// Restore the M5PM1 PWM0 duty and illuminate the red LED after wakeup.
#[cfg(feature = "sleep")]
fn restore_after_sleep(i2c: &mut SysI2c, saved_duty: u16) {
    touch_bus::apply_lamp(i2c, saved_duty);
    touch_bus::apply_red_led(i2c, true);
}

/// Transitions the system into light sleep after drawing the sleep screen,
/// and waits for a one-second hold on Button A or B to wake.
#[cfg(feature = "sleep")]
#[allow(clippy::too_many_arguments)]
async fn enter_sleep(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    btn_a: &mut Input<'static>,
    btn_b: &mut Input<'static>,
    lpwr: &mut LowPower<'static>,
    rotation: PageRotation,
) {
    // 1. Draw and paint the sleep notice to the e-paper panel.
    if paint_sleep_notice(i2c, panel, busy, planes, rotation)
        .await
        .is_err()
    {
        return;
    }

    // 2. Wait until Button A (and Button B) are fully released before arming sleep.
    while btn_a.is_low() || btn_b.is_low() {
        Timer::after(Duration::from_millis(10)).await;
    }
    Timer::after(Duration::from_millis(50)).await;

    // 3. Save active frontlight duty and turn off frontlight and red LED.
    let saved_duty = dim_for_sleep(i2c);

    // 4. Configure low-power wake paths on Button A (GPIO2) and Button B (GPIO3).
    let config = WakeupConfig::default().with_low_power_path(true);
    let _ = btn_a.apply_wakeup_config(&config);
    let _ = btn_b.apply_wakeup_config(&config);

    // 5. Sleep loop: sleep until low level on Button A or B, then qualify with 1-second hold.
    /// Required observed hold on either active-low wake button.
    const WAKE_HOLD: Duration = Duration::from_secs(1);
    /// Time between input samples while qualifying a wake.
    const WAKE_POLL: Duration = Duration::from_millis(10);
    loop {
        btn_a.listen(Event::LowLevel);
        btn_b.listen(Event::LowLevel);

        lpwr.sleep_light(RtcSleepConfig::default());

        btn_a.unlisten();
        btn_b.unlisten();
        btn_a.clear_interrupt();
        btn_b.clear_interrupt();

        // Qualify a wake only while a button is still held. A BLE wake or a
        // refused sleep goes through the same release and yield before retry.
        let wake_deadline = Instant::now() + WAKE_HOLD;
        let mut confirmed = false;
        while btn_a.is_low() || btn_b.is_low() {
            if Instant::now() >= wake_deadline {
                confirmed = true;
                break;
            }
            Timer::after(WAKE_POLL).await;
        }

        if confirmed {
            break;
        }

        // Accidental tap / short release (<1s): wait until buttons are idle high before sleeping again.
        while btn_a.is_low() || btn_b.is_low() {
            Timer::after(Duration::from_millis(10)).await;
        }
        Timer::after(Duration::from_millis(50)).await;
    }

    // 6. Confirmed wake-up: wait for button release so it doesn't trigger card navigation.
    while btn_a.is_low() || btn_b.is_low() {
        Timer::after(Duration::from_millis(10)).await;
    }
    Timer::after(Duration::from_millis(50)).await;

    share::BTN_A.store(true, core::sync::atomic::Ordering::Relaxed);
    share::BTN_B.store(true, core::sync::atomic::Ordering::Relaxed);

    // 7. Restore frontlight duty and red LED.
    restore_after_sleep(i2c, saved_duty);
}
