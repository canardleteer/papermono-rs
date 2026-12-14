# Not yet confirmed

Measurement backlog for this product. **Closed items leave this
file**; the fact goes into the matching `references/` page. Do
not grow a confirmed-history section here.

Both PaperMono (`C153`) and PaperMono-Lite (`C153-Lite`) have
live measurements in [measure.md](../references/measure.md),
including USB, flash size, and factory partition tables. C153 NFC
and LoRa results are also recorded there. This file lists remaining
questions; source documentation and firmware intent do not close
electrical measurements.

**Name the SKU.** Confirm on a physical unit of that variant.
A result on PaperMono does not confirm PaperMono-Lite, and the
reverse, unless you measured both.

Do not record another person’s MAC, serial, NVS, or flash image.
UART/USB geometry: [measure.md](../references/measure.md).

## How to close an item

1. Run the recipe (or read a schematic net that answers it).
   Record **which SKU** (`C153` or `C153-Lite`).
2. Write the result into the **Write the answer** target.
3. Delete the row and the recipe section from this file only
   when that SKU is settled. Keep the row if the other variant
   is still **not measured**.

Status is only `open`. If blocked on tools, say so in the recipe,
do not add a second status column.

A human must ask before any command opens a port.

When a human accepts a firmware flash, pack every safe
unattended probe into that image (root `AGENTS.md`,
**Pack one flash**). Do not spend a boot on I2C alone
if lamp, `FLAG`, leftover inputs, or (when asked)
`wifi n=` / `ble n=` can ride along. Packed listen-only scan
counts stay ask-first. The default `embassy-debug` image
includes interactive BLE / Wi-Fi cards; they are idle until
touch. No foreign MAC / BSSID / IRK. No NVS write.

For an authorized C153 timing session, use the
[unattended bench image](../../../../firmware/embassy-debug/README.md#c153-unattended-bench).
It collects digital observations in one boot. Verify physical button
gestures, glass appearance, RF output, and battery current on the unit.

Rule: a new named part in the SKILL product snapshot gets an
NYC row in the same change.

## Chip surface coverage

Every named IC has at least one functional NYC (not ACK-only).
Shared-chip recipes need separate evidence per SKU. Do **not**
initialize NFC/LoRa on Lite.

| Surface | SKU | NYC |
| --- | --- | --- |
| ESP32-S3R8 (USB, flash, straps) | C153, C153-Lite | [nyc-flash-id](#nyc-flash-id), [nyc-usb-vid](#nyc-usb-vid), [nyc-cpu-flash-runtime](#nyc-cpu-flash-runtime), [nyc-gpio0-strap](#nyc-gpio0-strap), [nyc-nvs-phy](#nyc-nvs-phy) |
| Octal PSRAM | C153, C153-Lite | [nyc-flash-id](#nyc-flash-id) |
| Wi-Fi 2.4 GHz + BLE | C153, C153-Lite | [nyc-wifi-ble](#nyc-wifi-ble) |
| SSD1677 | C153, C153-Lite | [nyc-epd-spi-clock](#nyc-epd-spi-clock), [nyc-otp-busy](#nyc-otp-busy), [nyc-lut-path](#nyc-lut-path), [nyc-canvas-orient](#nyc-canvas-orient), [nyc-partial-ghost](#nyc-partial-ghost), [nyc-panel-sheet](#nyc-panel-sheet) |
| FT6336G | C153, C153-Lite | [nyc-ft6336-area](#nyc-ft6336-area), [nyc-ft6336-points](#nyc-ft6336-points) |
| M5PM1 | C153, C153-Lite | [nyc-sleep-current](#nyc-sleep-current), [nyc-power-button](#nyc-power-button), [nyc-pm1-wake](#nyc-pm1-wake), [nyc-gpio0-strap](#nyc-gpio0-strap) |
| AW9967 frontlight (PWM0) | C153, C153-Lite | [nyc-frontlight](#nyc-frontlight) |
| M5IOE1 | C153, C153-Lite | leftover-pad rows; register reads remain item-specific |
| IP2315 | C153, C153-Lite | [nyc-ip2315-bus](#nyc-ip2315-bus), [nyc-charge-stat](#nyc-charge-stat) |
| BMI270 | C153, C153-Lite | [nyc-bmi270](#nyc-bmi270); INT [nyc-pm1-wake](#nyc-pm1-wake) |
| RX8130CE | C153, C153-Lite | [nyc-rx8130](#nyc-rx8130); INT [nyc-pm1-wake](#nyc-pm1-wake) |
| LMD4737 PDM | C153, C153-Lite | [nyc-pdm-mic](#nyc-pdm-mic) |
| Buzzer GPIO42 | C153, C153-Lite | [nyc-buzzer](#nyc-buzzer) |
| RGB LED | C153, C153-Lite | [nyc-rgb-led](#nyc-rgb-led) |
| microSD | C153, C153-Lite | [nyc-sdmmc-width](#nyc-sdmmc-width), [nyc-tf-det](#nyc-tf-det) |
| ST25R3916 | C153 | Confirmed live; Lite pads: [nyc-lite-nfc-pads](#nyc-lite-nfc-pads) |
| SX1262 die | C153 | [nyc-lora-session-recovery](#nyc-lora-session-recovery), [nyc-lora-tx-power](#nyc-lora-tx-power), [nyc-lora-async-timing](#nyc-lora-async-timing) |
| Stamp LoRa-1262 module | C153 | Confirmed live; Lite pads: [nyc-lite-lora-pads](#nyc-lite-lora-pads) |

## Index

| ID | Topic | Write the answer |
| --- | --- | --- |
| [nyc-flash-id](#nyc-flash-id) | JEDEC, flash size, PSRAM, eFuse, chip rev | [measure.md](../references/measure.md) |
| [nyc-usb-vid](#nyc-usb-vid) | Download-mode interfaces and C153 probe listing | [flashing.md](../references/flashing.md) |
| [nyc-cpu-flash-runtime](#nyc-cpu-flash-runtime) | Runtime CPU MHz and DIO vs QIO | [measure.md](../references/measure.md) |
| [nyc-nvs-phy](#nyc-nvs-phy) | Per-unit PHY cal vs M5 restore image | [safety.md](../references/safety.md) |
| [nyc-wifi-ble](#nyc-wifi-ble) | Scan counts, BLE pairing, WPA2 SoftAP, and RF output | [measure.md](../references/measure.md) |
| [nyc-gpio0-strap](#nyc-gpio0-strap) | `BOOT_OUT` during reset vs download | [pin-map.md](../references/pin-map.md) |
| [nyc-sleep-current](#nyc-sleep-current) | L0 / L1 / L2 / L3 currents | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-power-button](#nyc-power-button) | Short / double / hold timings | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-ip2315-bus](#nyc-ip2315-bus) | PYG11 isolate; low-VBAT hang | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-charge-stat](#nyc-charge-stat) | Charge current and done | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-pm1-wake](#nyc-pm1-wake) | IMU INT and RTC INT wake L1 | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-frontlight](#nyc-frontlight) | PWM0 duty vs visible lamp (AW9967) | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-epd-spi-clock](#nyc-epd-spi-clock) | OTP-Demo / M5GFX clock vs 20 MHz | [display.md](../references/display.md) |
| [nyc-otp-busy](#nyc-otp-busy) | BUSY polarity, pulse timing, and recovery per SKU | [display.md](../references/display.md) |
| [nyc-lut-path](#nyc-lut-path) | OTP 4-gray vs FreeInk host LUT | [display.md](../references/display.md) |
| [nyc-canvas-orient](#nyc-canvas-orient) | Corner and byte-boundary placement in four orientations per SKU | [display.md](../references/display.md) |
| [nyc-partial-ghost](#nyc-partial-ghost) | ~10 partials then full | [display.md](../references/display.md) |
| [nyc-panel-sheet](#nyc-panel-sheet) | `DEPG0397BBS770F3HP-XM` vs `epd-module` PDF | [datasheets.md](datasheets.md) |
| [nyc-ft6336-area](#nyc-ft6336-area) | 5–475 / 5–795 (`C153` still) | [touch.md](../references/touch.md) |
| [nyc-ft6336-points](#nyc-ft6336-points) | Contacts this FPC delivers | [touch.md](../references/touch.md) |
| [nyc-bmi270](#nyc-bmi270) | `CHIP_ID` payload `0x24` | [sensors.md](../references/sensors.md) |
| [nyc-rx8130](#nyc-rx8130) | Read `FLAG` `0x1D`; do not write `SEC` | [sensors.md](../references/sensors.md) |
| [nyc-pdm-mic](#nyc-pdm-mic) | Rate / slot / hole energy GPIO45/46 | [sensors.md](../references/sensors.md) |
| [nyc-sdmmc-width](#nyc-sdmmc-width) | 1-bit vs DAT0–DAT3 | [input-storage.md](../references/input-storage.md) |
| [nyc-tf-det](#nyc-tf-det) | Insert = 0 | [input-storage.md](../references/input-storage.md) |
| [nyc-lite-nfc-pads](#nyc-lite-nfc-pads) | Physical GPIO6 and PYG4 routing on C153-Lite | [pin-map.md](../references/pin-map.md) |
| [nyc-lite-lora-pads](#nyc-lite-lora-pads) | Physical LoRa SPI and control routing on C153-Lite | [pin-map.md](../references/pin-map.md) |
| [nyc-lora-session-recovery](#nyc-lora-session-recovery) | Sustained sessions; failed readback and cleanup recovery | [measure.md](../references/measure.md) |
| [nyc-lora-tx-power](#nyc-lora-tx-power) | Ping verification; module revision and actual RF output | [measure.md](../references/measure.md) |
| [nyc-lora-async-timing](#nyc-lora-async-timing) | Rail/reset timing, BUSY/NSS, timed RX/TX cleanup | [measure.md](../references/measure.md) |
| [nyc-rgb-led](#nyc-rgb-led) | Red not PWM; G/B range | [sensors.md](../references/sensors.md) |
| [nyc-buzzer](#nyc-buzzer) | GPIO42 resonance | [input-storage.md](../references/input-storage.md) |
| [nyc-enclosure-edges](#nyc-enclosure-edges) | Power / BUTTON A (UP) / BUTTON B (DOWN) / USB-C / SD vs photos | [enclosure.md](../references/enclosure.md) |

## Recipes

### nyc-flash-id

With an explicit live request, use `esptool.py flash-id` and
`espflash board-info` in download mode to check JEDEC manufacturer bytes,
PSRAM size, and eFuse flash mode and voltage on each SKU. Flash size, chip
revision, and encryption status are in
[hardware observations](../references/measure.md#usb-and-silicon).

### nyc-usb-vid

Check the `C153` probe listing and capture the USB interface roster in
download mode. Both SKUs enumerate as `303a:1001` in both modes. See
[measured USB](../references/flashing.md#usb-measured).

### nyc-cpu-flash-runtime

Measure CPU frequency and DIO versus QIO on the stock firmware for both
SKUs. Check the `C153` reference images separately. Compare the observations
with [factory demo configuration](../references/user-demo.md).

### nyc-nvs-phy

Does factory NVS contain PHY cal that M5 restore firmware does
not regenerate? Compare a snapshot of `nvs` / `phy_init` before
and after the official restore image (only if the owner accepts
the risk). [safety.md](../references/safety.md).

### nyc-wifi-ble

The [C153 bench](../references/measure.md#c153-embassy-bench) covers the
combined BLE modem sleep and Wi-Fi flash placement settings. It records
passive survey duration, WPA2 association and DHCP, passkey and GATT
behavior, and HTTP with and without a BLE connection. The individual
option comparisons, BLE scan counts, and RF output remain open.

Capture `wifi n=` and `ble n=` for `C153` in the same authorized session.
Omit BSSID, MAC, and IRK. Verify passkey pairing, DHCP, and JSON HTTP with
the current firmware on both SKUs. Desktop passkey pairing and encrypted
reconnect on `C153` are in the
[Bluetooth observations](../references/measure.md#bluetooth-reconnect).
Characterize Wi-Fi output with the configured ceiling.
[Hardware observations](../references/measure.md#shared-peripherals)
and [RF sources](../references/sources.md#wi-fi-transmit-power).

For each SKU, compare the baseline with BLE modem sleep and Wi-Fi fast-path
flash placement individually. Check advertising, passkey pairing from a
phone or PC, and reconnection. Repeat survey and SoftAP while BLE is
advertising and while paired. Record survey duration, DHCP and JSON HTTP
results, and `wifi_http` on CDC alongside the build settings.
[Build settings](../../../../docs/dependencies.md#optional-embassy-build-settings).

Check the Bluetooth card after closing a link from the peer and after
tapping **Disconnect** on the panel. Expect **Ready to pair** after
advertising resumes. Reconnect with the saved bond and verify the encrypted
token and CDC `pair state=bond_encrypted`. Connect another device and check
its passkey on the panel.

### nyc-gpio0-strap

Meter or scope GPIO0 vs `CHIP_PU` during a button reset and
during download entry. Is `BOOT_OUT` high, low, or Hi-Z at
strap sample? [pin-map.md](../references/pin-map.md).

### nyc-sleep-current

Timer wakes before and after CPU retention installation are in the
[C153 bench observations](../references/measure.md#c153-embassy-bench).
Use an attended session for the button wake path and battery current.

Meter **battery** current at L0 (`shutdown`), L1 retain, L2
(ESP sleep), L3A+L3B idle with panel asleep. USB unplugged.
Needs a current meter on the battery path (case open or a
battery lead). A USB wattmeter does not close this.
[power-and-sleep.md](../references/power-and-sleep.md).

For each SKU, compare default Button A light sleep with CPU power-down
and with both sleep options enabled. Verify that a short tap returns to
sleep, that either button held for about one second resumes the prior
card, and that frontlight duty and the red LED recover. Record USB-Serial/JTAG
behavior, wake latency with the hold reported separately, and battery
current with USB disconnected.

### nyc-power-button

Measure short, double, and hold-to-download timings on `C153`. The
power-off double-press interval also remains open on `C153-Lite`.
[Power-button behavior](../references/power-and-sleep.md#power-button-m5pm1).

### nyc-ip2315-bus

With VBAT low and USB connected, scan I2C with IP2315 mounted
vs isolated (`PYG11`). Confirm a hang and that isolate recovers
the bus. [power-and-sleep.md](../references/power-and-sleep.md).

### nyc-charge-stat

Record charge current and done indication on each SKU. Read M5PM1 battery
telemetry and briefly enable the IP2315 gate for the charge transaction.
Isolate the IP2315 afterward. See [charger](../references/power-and-sleep.md#charger-ip2315).

### nyc-pm1-wake

Run the official IMU and RTC wake examples and verify a fresh ESP boot
on each SKU. Verify GPIO4 `ext0` wake separately from PMIC shutdown.
[Power and sleep](../references/power-and-sleep.md) and
[factory demo firmware](../references/user-demo.md).

### nyc-frontlight

The [C153 bench](../references/measure.md#c153-embassy-bench) sampled the
expander enable and read back PWM0 through sleep and restoration.

Verify the physical brightness response to M5PM1 G3 `PWM0` and the
`EPD_VDD` prerequisite on `C153`. See
[frontlight wiring and observations](../references/power-and-sleep.md#frontlight).

### nyc-epd-spi-clock

Read OTP-Demo and M5GFX SPI Hz. If a human asks, log BUSY
timeouts at 10 MHz vs 20 MHz on a physical unit.
Name the SKU.
[display.md](../references/display.md).

### nyc-otp-busy

The [C153 bench](../references/measure.md#c153-embassy-bench) records
firmware-observed BUSY completions for all three OTP modes. The scope
trace, panel failure recovery, and glass appearance remain open.

On each of `C153` and `C153-Lite`, record EINK_BUSY, EINK_CS, and
EPD_RST during a gray update, a partial, both stages of a full
monochrome refresh, and the next wake from Deep Sleep Mode 1.
Accept a BUSY rise within 100 ms of each Master Activation and a fall
within 15 s of the rise. Check that follow-on SPI writes start after the
fall and that completion telemetry follows the final RAM and sleep writes.

For recovery, capture an observed timeout or use a software fault
injection that keeps GPIO18 as input and preserves the real idle check.
Expect `panel_error`, no follow-on panel command from the failed paint,
and responsive physical buttons. The recovery trace must show observed
idle before EPD_RST and both full monochrome activations before another
partial. Record analog-off standby from the factory example separately.
[Display BUSY and standby](../references/display.md#busy--standby).

### nyc-lut-path

Check the official OTP four-gray result on `C153`. Keep the vendor OTP
and FreeInk host waveform paths distinct when comparing sources. Use OTP
for this repository's firmware. See [display](../references/display.md) and
[safety](../references/safety.md).

### nyc-canvas-orient

For each SKU, paint asymmetric corner tones and paired marks across a
RAM byte boundary in the four `PageRotation` holds. Confirm gray levels,
row direction and bit order, and upright monochrome marks at the same
positions. Record which holds were visible on glass. The existing
`C153-Lite` USB-C-down observation is in
[display](../references/display.md#orientation).

### nyc-partial-ghost

For each SKU, record ten completed partials with the policy enabled.
Include status and orientation updates on the same card. Use the
activation trace to identify individual updates. Expect the next
monochrome update to complete both full stages and emit `otp_mono`.
Record residual ink before and after that full refresh. A failed
partial forces a baseline rebuild as described in [nyc-otp-busy](#nyc-otp-busy).
[Display refresh policy](../references/display.md).

### nyc-panel-sheet

Search cached `epd-module.md` for `DEPG0397BBS770F3HP-XM` (or
the FPC silkscreen on a unit). If the PN is absent, leave the
gap. [datasheets.md](datasheets.md).

### nyc-ft6336-area

Tap inside and outside the 5–475 × 5–795 active rectangle on `C153`.
[Touch active area](../references/touch.md#active-area).

### nyc-ft6336-points

Verify how many simultaneous contacts the installed touch module
reports on each SKU. [Touch contacts](../references/touch.md#contacts--multi-touch).

### nyc-bmi270

Read `CHIP_ID` on `C153` and check the `0x24` response. Test INT wake
separately under [nyc-pm1-wake](#nyc-pm1-wake).
[BMI270](../references/sensors.md#bmi270).

### nyc-rx8130

Read `FLAG` on `C153` without writing `SEC`, which clears the sub-second
chain. Check INT wake separately under [nyc-pm1-wake](#nyc-pm1-wake).
[RX8130CE](../references/sensors.md#rx8130ce).

### nyc-pdm-mic

Compare left and right slots and measure rail settling to the first valid
sample. Confirm waveform polarity and case-opening response on both SKUs.
Use the official factory demo's `PYG12` and 16 kHz right-slot settings as
the starting point. [PDM microphone](../references/sensors.md#pdm-microphone).

### nyc-sdmmc-width

Identify a card at 1-bit and at 4-bit. Official DAT0–3 and
UserDemo 4-bit vs FreeInk 1-bit.
[input-storage.md](../references/input-storage.md).

### nyc-tf-det

Empty slot vs inserted: `PYG1` level. Official insert = 0.
[input-storage.md](../references/input-storage.md).

### nyc-lite-nfc-pads

Determine whether GPIO6 and `PYG4` reach unused pads on a physical
`C153-Lite`. The HMI drawing identifies the RFID block as `NC`.
Keep the pins undriven. [Pin map](../references/pin-map.md#lite-leftover-pads).

### nyc-lite-lora-pads

Determine whether GPIO5/21/38–41, `PYG2`/`PYG10`, and M5PM1 `G2`
reach unused pads on a physical `C153-Lite`. The HMI drawing identifies
the LoRa block as `NC`. Keep the pins undriven.
[Pin map](../references/pin-map.md#lite-leftover-pads).

### nyc-rgb-led

Check the M5PM1 `LED_EN_PP` red status output on `C153`. Sweep the
green and blue PWM channels on both SKUs. [RGB LED](../references/sensors.md#rgb-led).

### nyc-buzzer

Sweep the GPIO42 buzzer on each SKU to measure resonance and sound
pressure. See the [buzzer wiring](../references/input-storage.md).

### nyc-enclosure-edges

Confirm the power, button, mic, USB-C, and SD positions on `C153`
with the panel facing forward and USB-C down.
[Enclosure orientation](../references/enclosure.md).

### nyc-lora-session-recovery

The [C153 bench](../references/measure.md#c153-embassy-bench) confirms
shutdown after passive RX and one sweep and checks GPIO4 cleanup on
normal completion and cancellation of the isolated guard. Investigate
the initial discovery chip warning and test a physical touch stop.

For `C153`, verify a sustained session retains antenna control high across
packet, standby and channel changes and preserves counters on repeated active
startup. Exercise mismatch/readback failure and successful recovery with
controlled faults, including an interrupted operation followed by a new card
action. Do not infer failure-path behavior from a successful receive. Digital
control confirmation remains distinct from RF-path validation.
Stop a receive window and a sweep with a short touch. Verify that normal
touch actions resume and that each radio action can start again after
cleanup.

### nyc-lora-tx-power

For `C153`, capture the current ping's three lifecycle checks and hardware TX
timeout response. Identify the fitted Stamp module revision and characterize
RF output for the retained PA/OCP profile. Compare against catalog `sx1262`
Rev 2.2 §13.1.14.1 “PA Optimal Settings” using the board's actual matching
network. Module connectors, a successful digital readback, and a decoded packet
cannot establish transmitted power. See [source leads](../references/sources.md#sx1262-document-and-module-variants).

See the [RX antenna and TX power source conflicts](../references/sources.md#papermono-lora-antenna-and-power-conflicts).

### nyc-lora-async-timing

Confirm the current tutorial's rail-first 200 ms wait, 100 ms reset assertion
and 200 ms release wait across C153 supply conditions. Host mocks establish
sequencing only. Measure one-us post-NSS settling and cooperative BUSY timing;
exercise reception during packet bursts and timed-RX RTC cleanup. The host
tests cover IRQ acknowledgement and wrapping FIFO offsets, but sticky IRQ
snapshots cannot distinguish repeated arrivals of the same bit.
