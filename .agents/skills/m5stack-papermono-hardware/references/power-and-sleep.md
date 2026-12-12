# Power and sleep

M5PM1 / M5IOE1 rails. Pin numbers:
[pin-map.md](pin-map.md). Hazards:
[safety.md](safety.md). Official Arduino page:
[M5PM1 & M5IOE1](https://docs.m5stack.com/en/arduino/papermono/m5pm1_m5ioe1).

Sequences below are **vendor intent**. Currents, button timings,
and wake-from-L1 are **not measured**. Name the SKU
(`C153` vs `C153-Lite`). See
[nyc-sleep-current](../resources/not-yet-confirmed.md#nyc-sleep-current),
[nyc-power-button](../resources/not-yet-confirmed.md#nyc-power-button),
[nyc-pm1-wake](../resources/not-yet-confirmed.md#nyc-pm1-wake).

## Power button (M5PM1)

Official product notes:

- Power on / reset: short press once
- Power off: two presses in succession
- Download: hold ~2 s until the red LED blinks, then release

On `C153-Lite`, a short press of about 0.25 s resets the ESP, and a hold
of about 2 s reaches download mode. The small red `LED_EN_PP` beside the
button blinks. With USB unplugged, a double press turns the unit off.
[Open power-button measurements](../resources/not-yet-confirmed.md#nyc-power-button).

## Rail levels (not a series stack)

L1–L3B inputs all come from L0 (`SYS_VBUS`), independently.
After M5PM1 powers on, L1, L2, and L3A enable automatically.
M5Unified then uses M5IOE1 to enable L3B.

| Level | What is newly on | Switch |
| --- | --- | --- |
| L0 | M5PM1 + RTC from battery; button on/off; RTC wake | Always, until battery is dead |
| L1 | IMU (`3V3_L1_EN` / `setLdoEnable`) | M5PM1 LDO |
| L2 / L3A | ESP32-S3, LoRa, NFC, M5IOE1, key pull-ups, touch INT, buzzer, LED red (`3V3_L2_EN` / `setDcdcEnable`) | M5PM1 DCDC. ESP sleeping = L2; running = L3A |
| L3B | Display, touch, microSD detect, PDM, RGB G/B | M5IOE1, per peripheral |

`pm1.shutdown()` returns to L0 by default (only M5PM1 powered).
ESP32 can ask the PMIC to drop L2 → L1/L0.

L1 retain + IMU/RTC wake: `setLdoEnable(true)`,
`ldoSetPowerHold(true)`, then `shutdown()`. After wake, M5PM1
repeats L0/L1/L2 and the ESP32 runs `setup()` again. That is
documented Arduino behavior, not a measured current.

UserDemo eval paths (`app_sleep_wake.cpp`, `app_shutdown.cpp`;
[user-demo.md](user-demo.md)):

- IMU: BMI270 any-motion INT1 → PM1 G4 falling, then
  `pm1.shutdown()` with LDO hold. Probe `0x68`, fallback
  `0x69`.
- RTC: `rtc.setTimerIRQ(10000)` → PM1 G0 falling, then
  `pm1.shutdown()`.
- Touch: ESP `esp_deep_sleep_start` with `ext0` on GPIO4 low;
  touch EN/RST stay high; PM1/M5IOE1 I2C idle sleep 1 s.
- Shutdown: `ldoSetPowerHold(false)` then `pm1.shutdown()`.

Sheet `BATT_LVP` power-on recovery includes **5VIN
inserted**. A USB-in `SYS_CMD` off can bounce straight
back to L2.

On `C153-Lite`, a PMIC shutdown attempt with USB connected did not keep
the lamp off. After USB was unplugged, the lamp returned in 2–3 s in the
same boot. CDC reported `sleep abort` and `VIN`/`RSTBTN` wake sources.
Confirm RTC and IMU wake separately. [Wake checks](../resources/not-yet-confirmed.md#nyc-pm1-wake).

### Interactive button sleep and wake

The Embassy `sleep` feature uses ESP32-S3 light sleep. Observed on
`C153-Lite`:

- **Trigger:** Holding BUTTON A (GPIO2) for ~2 s enters light sleep.
- **Display:** Panel renders "sleeping, press A or B for 1 second to restart".
- **Power down:** Frontlight PWM0 set to 0; M5PM1 red status LED (`LED_EN_PP`)
  extinguished by clearing bit 4 of register `0x06` (`PWR_CFG`) over I2C,
  eliminating ~1–3 mA ballast current drain.
- **Light sleep:** ESP32-S3 `LowPower::sleep_light(RtcSleepConfig::default())`
  with low-power wake paths on BUTTON A and BUTTON B (GPIO2 and GPIO3,
  `Event::LowLevel`).
- **USB drop:** Halting the XTAL/PLL clocks causes USB-Serial/JTAG to drop off
  the host USB bus (confirmed live via `cargo xtask monitor` disconnect).
- **Wake qualification:** Brief accidental contacts (<1 s) stay asleep.
  Holding BUTTON A or BUTTON B for ~1 s qualifies wake-up, restores the M5PM1
  red LED, restores frontlight PWM duty, and repaints the prior card.
- **Power button:** Short press (~0.25 s) during light sleep resets into a
  clean cold boot.

### Optional ESP32-S3 sleep settings

`sleep-cpu-powerdown` installs the HAL's CPU retention DMA buffer in
bootloader-reclaimed RAM for Button A light sleep. The GPIO2 and GPIO3
wake paths, PMIC frontlight and red LED, and SSD1677 sleep notice use the
interactive path above. The saved CPU state restores on wake.
[HAL CPU retention](https://github.com/esp-rs/esp-hal/pull/6288).

`ble-modem-sleep` lets the controller sleep on the existing ESP32-S3 BLE
clock. The controller can request a wake, and the interactive UI still
qualifies wake from the observed button level. Measure resume and current
for each SKU and check BLE behavior with both options enabled.
[esp-radio BLE modem sleep](https://github.com/esp-rs/esp-hal/pull/6376).
[Sleep measurements](../resources/not-yet-confirmed.md#nyc-sleep-current).

## Charger (IP2315)

I2C 7-bit `0x75` (sheet 8-bit write `0xEA` / read `0xEB`),
gated by M5IOE1 `PYG11_PWM3`. I2C high is **VBAT**. Pins 8/9
mux LED vs I2C; at VIN power-on both must sample high or the
chip stays in LED mode. Official: do not keep it on the bus.
Low VBAT + USB can fail that detect and hang neighbors.
Max 400 kbps.
[nyc-ip2315-bus](../resources/not-yet-confirmed.md#nyc-ip2315-bus),
[nyc-charge-stat](../resources/not-yet-confirmed.md#nyc-charge-stat).

M5PM1 also exposes battery/charging telemetry in its driver.
Prefer that for UI; use IP2315 only when a register on that
chip is required, then isolate.

M5Unified ([Power_Class.cpp#L72-L96](https://github.com/m5stack/M5Unified/blob/8530f5377d782e4a25a6c482de2e71c3f75ca8eb/src/utility/Power_Class.cpp#L72-L96))
enables the gate by driving M5IOE1 `PYG11` high, waits 2 ms for the rail/bus to
settle, and then polls the IP2315 status register up to 64 times in a retry
loop to verify communication readiness before reading charge state.

On `C153-Lite` with USB connected, M5PM1 reported battery and VIN present
and charging enabled. IP2315 NAKed when gated on and after isolation.
Charge current and completion remain open on both SKUs. See
[charge status](../resources/not-yet-confirmed.md#nyc-charge-stat).

The Embassy Legend card uses M5PM1 ADC readings and refreshes every
60 s with IP2315 isolated. `m5pm1::battery_percent` maps 3300–4150 mV
linearly to 0–100%. USB power is detected through `PWR_SRC` and VIN.

## Frontlight

Official pin map: M5PM1 G3 PWM (`BL_FB`). Schematic V0.6.2:
**AW9967DNR** on `EINK_BL`. Those are the same path (PWM
drives the boost), not a pick-one conflict. FreeInk’s AW9967
name is schematic-true. M5PM1 PWM defaults to open-drain.
UserDemo sets the lamp with `display.setBrightness` (M5GFX →
that PWM). FreeInk Paper Mono: G3 alt-function **PWM0**,
duty pair `PWM0_L` / `PWM0_HC`, frequency 5 kHz
(`PWM_FREQ_L`), 12-bit, enable bit on the high byte.
GPIO3 mux bits `11` (`0xC0`) select that engine, not PWM1.

One CTRL into one AW9967. Official HTML names **brightness**
only. There is no second LED string / warm PWM on this
product. FreeInk Paper Mono sets `gpioWarm`
`PIN_UNASSIGNED`; `setColorTemperature` records a percent
and does not drive hardware. CrossPoint Reader’s warmth
slider is gated on `hasColorTemperature()` (cool **and**
warm GPIOs). That is true on X4 Pro / Murphy M4, not here.

On `C153-Lite`, G3 `PWM0` changes lamp brightness. At the same duty, the
lamp stays dark with `EPD_VDD` off and lights with it on. The test used
`PYG3` without resetting or refreshing the panel. Verify this rail
prerequisite on `C153`. [Frontlight check](../resources/not-yet-confirmed.md#nyc-frontlight).

## Do not

- Drive GPIO45/46 as a software power latch.
- Leave L3B EPD rail on across a shutdown without an OTP
  deep-sleep command if the OTP example says otherwise (read
  OTP-Demo; do not guess analog rails).
- Keep IP2315 mounted “so the gauge is always there”.
