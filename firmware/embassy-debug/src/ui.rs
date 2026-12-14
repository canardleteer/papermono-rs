//! Eight-card interactive UI state machine and navigation controller.
//!
//! # Architecture & Navigation Model
//! This module coordinates the high-level interactive user experience:
//!
//! - **Eleven-Card Finite State Machine**: Cycles sequentially through the UI scenes:
//!   `Splash` ↔ `MeshCoreListen` ↔ `MeshCoreTest` ↔ `Nfc` ↔ `WifiAp` ↔ `WifiSurvey` ↔ `Bluetooth` ↔ `Legend` ↔ `Shapes` ↔ `Tones` ↔ `Targets`.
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

use core::cell::Cell;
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
use papermono_log::{Edge, Scene, TouchSample, BUTTON_HOLD_PCM_MS};
use static_cell::ConstStaticCell;

use crate::cdc;
use crate::draw;
use crate::ioe::SysI2c;
use crate::painted::PaintedView;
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

/// Navigation intent decoded from button presses, card actions or telemetry.
#[derive(Clone, Copy)]
enum Nav {
    /// Navigate to previous card.
    Prev,
    /// Navigate to next card.
    Next,
    /// Auto-refresh the current card with live telemetry.
    Refresh,
    /// Run one of the same MeshCore sessions from the glass or native USB.
    #[cfg(feature = "c153")]
    MeshCore(crate::meshcore::Request),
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
    let mut ble_touch_down = false;
    let mut button_touch_down = false;
    let mut completed = PaintedView::new();
    #[cfg(feature = "c153")]
    let mut mesh_results = [None; 2];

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
        let mut painted_pair = None;
        let mut disconnect_rev = None;
        while crate::bench::active() {
            let pair = crate::radio::pair_view();
            if painted_pair != Some(pair) {
                let view = View {
                    scene: Scene::Bluetooth,
                    rotation,
                    card: draw::Card::Bluetooth(pair.0),
                };
                disconnect_rev = paint(&mut i2c, &mut panel, &busy, planes, &mut completed, view)
                    .await
                    .ok()
                    .map(|_| pair.1);
                painted_pair = Some(pair);
            }
            // GPIO4 keeps unattended polls off the shared system I2C bus.
            let sample = touch_bus::read_points(&mut i2c, tp.is_high(), false);
            handle_ble_touch(&sample, disconnect_rev, rotation, &mut ble_touch_down);
            Timer::after(Duration::from_millis(NAV_POLL_MS.into())).await;
        }
    }

    loop {
        let pending = Cell::new(None);
        let ble = (scene == Scene::Bluetooth).then(crate::radio::pair_view);
        let wifi =
            matches!(scene, Scene::WifiSurvey | Scene::WifiAp).then(crate::radio::wifi_state_rev);
        #[cfg(feature = "c153")]
        let mesh = mesh_results[mesh_index(scene)]
            .map_or(draw::MeshState::Idle, draw::MeshState::Finished);
        let view = View::capture(
            &mut i2c,
            scene,
            rotation,
            ble,
            #[cfg(feature = "c153")]
            mesh,
        );
        let painted = paint_with_buttons(
            &mut i2c,
            &mut panel,
            &busy,
            planes,
            &mut completed,
            view,
            &btn_a,
            &btn_b,
            &pending,
        )
        .await;

        // The target walker owns the panel until it completes its final white
        // clear. Failed or aborted walks leave no reusable view.
        if scene == Scene::Targets && matches!(painted, Ok(true)) && pending.get().is_none() {
            match targets::walk(&mut i2c, &mut panel, &btn_a, &btn_b, &tp, &busy).await {
                WalkEnd::Done => {}
                WalkEnd::PaintFailed => completed.invalidate(),
                WalkEnd::AbortPrev => {
                    completed.invalidate();
                    pending.set(Some(Nav::Prev));
                }
                WalkEnd::AbortNext => {
                    completed.invalidate();
                    pending.set(Some(Nav::Next));
                }
            }
        }

        let ctx = NavContext {
            scene,
            ble,
            wifi,
            card_painted: painted.is_ok(),
            rotation,
            ble_touch_down: &mut ble_touch_down,
            button_touch_down: &mut button_touch_down,
        };
        let nav = if let Some(pending) = pending.get() {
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
                &mut completed,
            )
            .await
            else {
                continue;
            };
            nav
        };

        #[cfg(feature = "radio")]
        if nav.leaves_card()
            && scene == Scene::WifiSurvey
            && crate::radio::wifi_mode() == crate::radio::WifiMode::SurveyScanning
        {
            crate::radio::send_wifi_cmd(crate::radio::WifiCommand::StopSurvey);
        }
        #[cfg(feature = "c153")]
        let nav = if let Nav::MeshCore(request) = nav {
            scene = match request.mode {
                crate::meshcore::Mode::Listen => Scene::MeshCoreListen,
                _ => Scene::MeshCoreTest,
            };
            let view = View::capture(&mut i2c, scene, rotation, None, draw::MeshState::Running);
            let (result, after) = run_mesh_card(
                &mut i2c,
                &mut panel,
                &busy,
                planes,
                &mut completed,
                view,
                &btn_a,
                &btn_b,
                &mut tp,
                request,
            )
            .await;
            if let Some(result) = result {
                mesh_results[mesh_index(scene)] = Some(result);
            }
            after.unwrap_or(Nav::Refresh)
        } else {
            nav
        };

        match nav {
            Nav::Prev => scene = scene.prev_for_model(has_radios),
            Nav::Next => scene = scene.next_for_model(has_radios),
            Nav::Refresh => {}
            #[cfg(feature = "c153")]
            Nav::MeshCore(_) => unreachable!("session handled before navigation"),
            #[cfg(feature = "sleep")]
            Nav::Sleep => {
                completed.invalidate();
                enter_sleep(
                    &mut i2c, &mut panel, &busy, planes, &mut btn_a, &mut btn_b, &mut lpwr,
                    rotation,
                )
                .await;
            }
        }
    }
}

impl Nav {
    /// Whether navigation leaves the current card and should stop its survey.
    #[cfg(feature = "radio")]
    fn leaves_card(self) -> bool {
        match self {
            Self::Prev | Self::Next => true,
            #[cfg(feature = "c153")]
            Self::MeshCore(_) => true,
            _ => false,
        }
    }
}

/// The contents and rotation used to compose one completed frame.
#[derive(Clone, Copy, PartialEq, Eq)]
struct View {
    /// Scene token and OTP policy.
    scene: Scene,
    /// Orientation applied to both SPI2 planes.
    rotation: PageRotation,
    /// Exact visible inputs, without touch-action revision counters.
    card: draw::Card,
}

impl View {
    /// Sample each relevant producer once before starting panel writes.
    /// Only the legend reads fresh system I2C measurements here.
    fn capture(
        i2c: &mut SysI2c,
        scene: Scene,
        rotation: PageRotation,
        pair: Option<(crate::radio::BlePairStatus, u32)>,
        #[cfg(feature = "c153")] mesh: draw::MeshState,
    ) -> Self {
        let card = match scene {
            Scene::Splash => draw::Card::Splash,
            Scene::Shapes => draw::Card::Shapes,
            Scene::Legend => draw::Card::Legend(Some(touch_bus::refresh_battery(i2c).into())),
            Scene::Bluetooth => {
                draw::Card::Bluetooth(pair.unwrap_or_else(crate::radio::pair_view).0)
            }
            Scene::WifiSurvey => {
                draw::Card::WifiSurvey(crate::radio::wifi_mode(), crate::radio::wifi_survey_data())
            }
            Scene::WifiAp => draw::Card::WifiAp(crate::radio::wifi_ap_status()),
            Scene::Nfc => draw::Card::Nfc(crate::nfc::card_state()),
            #[cfg(feature = "c153")]
            Scene::MeshCoreListen | Scene::MeshCoreTest => draw::Card::MeshCore {
                test: scene == Scene::MeshCoreTest,
                state: mesh,
                fault: crate::lora::fault(),
                available: crate::lora::boot_available(),
            },
            #[cfg(not(feature = "c153"))]
            Scene::MeshCoreListen | Scene::MeshCoreTest => draw::Card::MeshCoreUnavailable,
            Scene::Tones => draw::Card::Tones,
            Scene::Targets => draw::Card::Targets,
        };
        Self {
            scene,
            rotation,
            card,
        }
    }
}

/// The displayed frame's input mapping and revisions. Changes that arrive
/// during BUSY are still pending when the UI begins its next poll.
struct NavContext<'a> {
    /// Current scene in the carousel.
    scene: Scene,
    /// BLE state and action revision sampled before the paint.
    ble: Option<(crate::radio::BlePairStatus, u32)>,
    /// Wi-Fi manager revision sampled before the paint.
    wifi: Option<u32>,
    /// Only confirmed glass may accept an on-screen action.
    card_painted: bool,
    /// Captured orientation for touch hit testing.
    rotation: PageRotation,
    /// Track a single finger across status redraws.
    ble_touch_down: &'a mut bool,
    /// Avoid retriggering Wi-Fi, NFC and MeshCore actions on a held finger.
    button_touch_down: &'a mut bool,
}

/// Render the captured frame while keeping BUTTON A and BUTTON B responsive.
/// Only the button future is cancelled when the complete SPI2 paint returns.
#[allow(clippy::too_many_arguments)]
async fn paint_with_buttons(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    completed: &mut PaintedView<View>,
    view: View,
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    pending: &Cell<Option<Nav>>,
) -> Result<bool, PanelError> {
    match select(
        paint(i2c, panel, busy, planes, completed, view),
        monitor_buttons_during_paint(btn_a, btn_b, pending),
    )
    .await
    {
        Either::First(result) => result,
        Either::Second(never) => match never {},
    }
}

/// Continuously samples tactile buttons during lengthy e-paper refreshes, capturing
/// clicks into `pending_nav` and providing instant audible key-click feedback.
async fn monitor_buttons_during_paint(
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    pending_nav: &Cell<Option<Nav>>,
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
                    && pending_nav.get().is_none()
                {
                    pending_nav.set(Some(Nav::Sleep));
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
            if !held && pending_nav.get().is_none() {
                crate::beep::click();
                pending_nav.set(Some(Nav::Prev));
            }
        } else {
            prev_a = now_a;
        }

        // BUTTON B down-press (falling edge) triggers immediate key-click and queues next card
        if prev_b && !now_b && pending_nav.get().is_none() {
            crate::beep::click();
            pending_nav.set(Some(Nav::Next));
        }
        prev_b = now_b;
    }
}

/// Return false for an identical completed frame. Otherwise compose from
/// the captured inputs and record those same inputs after BUSY completes.
async fn paint(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    completed: &mut PaintedView<View>,
    view: View,
) -> Result<bool, PanelError> {
    if !completed.begin(&view) {
        return Ok(false);
    }
    share::store_scene(view.scene);
    cdc::scene(view.scene);
    if view.scene == Scene::Targets {
        panel.enter_mono(i2c, busy).await?;
    } else {
        if let Some(us) = draw::render(view.card, &mut planes.bw, &mut planes.red, view.rotation) {
            cdc::snowflake(us);
        }
        if view.scene.uses_gray() {
            panel.paint_gray(i2c, &planes.bw, &planes.red, busy).await?;
        } else {
            panel
                .paint_mono_fast(i2c, &planes.bw, &planes.red, busy)
                .await?;
        }
    }
    completed.complete(view);
    // The heartbeat replays scene and panel stamps. This event identifies a
    // Bluetooth frame that actually completed its own BUSY cycle.
    if let draw::Card::Bluetooth(status) = view.card {
        let state = match status {
            crate::radio::BlePairStatus::Starting => "starting",
            crate::radio::BlePairStatus::Advertising => "advertising",
            crate::radio::BlePairStatus::Connected => "connected",
            crate::radio::BlePairStatus::Pairing(_) => "pairing",
            crate::radio::BlePairStatus::Success => "secured",
            crate::radio::BlePairStatus::Disconnecting => "disconnecting",
            crate::radio::BlePairStatus::Failed(_) => "failed",
            crate::radio::BlePairStatus::Disabled => "disabled",
        };
        if let Some(stamp) = crate::panel::last() {
            esp_println::println!("simple-debug: pair_paint state={state} mode={}", stamp.mode);
        }
    }
    Ok(true)
}

/// Map the two MeshCore scenes onto their independent last-window summaries.
#[cfg(feature = "c153")]
fn mesh_index(scene: Scene) -> usize {
    usize::from(scene == Scene::MeshCoreTest)
}

/// Paint Stop before leasing SPI3. Keep the GPIO4 falling edge pending and
/// poll physical navigation and host cancellation concurrently. Only the
/// button watcher is cancelled. The radio must finish and verify shutdown
/// before advancing to another card or Button A sleep.
#[cfg(feature = "c153")]
#[allow(clippy::too_many_arguments)]
async fn run_mesh_card(
    i2c: &mut SysI2c,
    panel: &mut Panel,
    busy: &Input<'static>,
    planes: &mut Planes,
    completed: &mut PaintedView<View>,
    view: View,
    btn_a: &Input<'static>,
    btn_b: &Input<'static>,
    tp: &mut Flex<'static>,
    request: crate::meshcore::Request,
) -> (Option<crate::lora::Finished>, Option<Nav>) {
    use crate::{lora, mesh_control};

    mesh_control::begin(request.id);
    let pending = Cell::new(None);
    let run = async {
        if !lora::boot_available() {
            mesh_control::reject(request.id, "radio_fault");
            return None;
        }
        if paint(i2c, panel, busy, planes, completed, view)
            .await
            .is_err()
        {
            mesh_control::reject(request.id, "panel_paint");
            return None;
        }
        if request.id == 0 {
            // Drain the Start contact while the radio is still parked. During
            // the session no FT6336G I2C reads contend with the radio controls.
            let release = Instant::now() + Duration::from_millis(400);
            while tp.is_low() && Instant::now() < release && pending.get().is_none() {
                let _ = touch_bus::read_points(i2c, false, false);
                Timer::after(Duration::from_millis(NAV_POLL_MS.into())).await;
            }
        }
        let touch = lora::arm_touch_stop(tp);
        let stop = || {
            match pending.get() {
                Some(Nav::Prev | Nav::Next) => return Some(lora::End::Navigation),
                #[cfg(feature = "sleep")]
                Some(Nav::Sleep) => return Some(lora::End::Sleep),
                _ => {}
            }
            if mesh_control::stopped(request.id) {
                return Some(lora::End::Host);
            }
            touch.is_interrupt_set().then_some(lora::End::Touch)
        };
        Some(
            lora::run(
                i2c,
                request.id,
                request.mode,
                lora::WINDOW,
                request.utc,
                stop,
            )
            .await,
        )
    };
    let result = match select(run, monitor_buttons_during_paint(btn_a, btn_b, &pending)).await {
        Either::First(result) => result,
        Either::Second(never) => match never {},
    };
    mesh_control::end();
    (
        result,
        pending
            .get()
            .filter(|_| result.is_none_or(|result| result.parked)),
    )
}

/// Route one FT6336G contact on the painted Disconnect control to the BLE
/// worker. Track the held finger through redraws and delegate link teardown
/// to the task that owns the controller.
fn handle_ble_touch(
    sample: &TouchSample,
    painted_revision: Option<u32>,
    rotation: PageRotation,
    touch_down: &mut bool,
) {
    let down = sample.n > 0;
    let was_down = core::mem::replace(touch_down, down);
    let Some(revision) = painted_revision.filter(|_| down && !was_down) else {
        return;
    };
    let hit = display::framebuffer_to_page(sample.x, sample.y, rotation)
        .is_some_and(|(x, y)| draw::bluetooth_disconnect_hit(x, y, rotation));
    if hit && crate::radio::request_ble_disconnect(revision) {
        crate::beep::click();
    }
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
    mut ctx: NavContext<'_>,
    #[cfg_attr(not(feature = "orient"), allow(unused_variables))] rotation: &mut PageRotation,
    completed: &mut PaintedView<View>,
) -> Option<Nav> {
    let mut prev_a = btn_a.is_high();
    let mut prev_b = btn_b.is_high();
    let mut a_down: Option<Instant> = None;
    let mut a_held = false;
    let started = Instant::now();
    let legend_refresh_at = (ctx.scene == Scene::Legend)
        .then(|| started + Duration::from_millis(LEGEND_AUTO_REFRESH_MS.into()));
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
        let ble_touch_rev = ctx
            .ble
            .filter(|_| ctx.card_painted)
            .map(|(_, revision)| revision);
        handle_ble_touch(&sample, ble_touch_rev, ctx.rotation, ctx.ble_touch_down);

        // Wi-Fi action button is laid out in page space; map physical touch → page.
        if sample.n >= 1 {
            if ctx.card_painted && !*ctx.button_touch_down {
                *ctx.button_touch_down = true;
                let is_hit = display::framebuffer_to_page(sample.x, sample.y, ctx.rotation)
                    .is_some_and(|(px, py)| draw::bottom_action_hit(px, py, ctx.rotation));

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
                        let (bx, by, bw, bh) = draw::bottom_action_rect(ctx.rotation);
                        draw::invert_page_rect(
                            &mut planes.bw,
                            &mut planes.red,
                            bx,
                            by,
                            bw,
                            bh,
                            ctx.rotation,
                        );
                        completed.invalidate();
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
                        completed.invalidate();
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

                #[cfg(feature = "c153")]
                if is_hit && crate::lora::boot_available() {
                    let mode = match ctx.scene {
                        Scene::MeshCoreListen => Some(crate::meshcore::Mode::Listen),
                        Scene::MeshCoreTest => Some(crate::meshcore::Mode::Test),
                        _ => None,
                    };
                    if let Some(mode) = mode {
                        crate::beep::click();
                        return Some(Nav::MeshCore(crate::meshcore::Request {
                            id: 0,
                            mode,
                            utc: None,
                        }));
                    }
                }
            }
        } else {
            *ctx.button_touch_down = false;
        }

        #[cfg(feature = "c153")]
        if let Some(request) = crate::mesh_control::take() {
            return Some(Nav::MeshCore(request));
        }

        // Check what was sampled before BUSY, rather than acknowledging
        // producer updates that never supplied pixels to a completed frame.
        if ctx
            .ble
            .is_some_and(|view| crate::radio::pair_view() != view)
            || ctx
                .wifi
                .is_some_and(|rev| crate::radio::wifi_state_rev() != rev)
        {
            return Some(Nav::Refresh);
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
    let mut completed = PaintedView::new();
    for scene in [Scene::Splash, Scene::Shapes, Scene::Tones] {
        let started = Instant::now();
        let view = View::capture(i2c, scene, rotation, None, draw::MeshState::Idle);
        let result = paint(i2c, panel, busy, planes, &mut completed, view)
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
