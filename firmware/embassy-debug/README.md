# embassy-debug-fw

Embassy staged image for PaperMono (`C153` default, or `C153-Lite` with
`--no-default-features --features lite`). USB-Serial/JTAG prints the same
`simple-debug:` lines as the proof-of-life image, with `hello
image=embassy-debug`. Host-tested line format:
[`crates/papermono-log`](../../crates/papermono-log)
(wire prefix `simple-debug:`).

Set up the [Xtensa toolchain](../../docs/getting-started.md#the-firmware-xtensa).

On the unit:

- Cold boot paints a 1-bit Ferris splash and `papermono-rs`
  (USB-C down). Original Ferris: Karen Rustad Tölva
  ([rustacean.net](https://rustacean.net/)). Line-art
  monification details in [assets/SOURCE.md](assets/SOURCE.md).
- BUTTON A previous card (short press release), BUTTON B next
  (press down). Presses during panel refreshes are queued so
  rapid navigation clicks are never dropped. On `C153`, the walk is splash →
  lora_scan (channel energy & packet sweeper) →
  lora (test ping + packet sniffer) → nfc (ISO14443-A tag poll) →
  wifi hotspot (WPA2 SoftAP + JSON HTTP) → wifi survey (channel scan) →
  bluetooth (BLE passkey pairing) → legend (pinout, touch rails, sleep) →
  shapes (procedural 3-degree Koch snowflake benchmark) → four-gray tones →
  touch targets (11 cards). On `C153-Lite`, the radio cards are bypassed
  automatically, presenting an 8-card walk.
- Slide the right edge for the lamp (top bright, bottom dim).
- Slide the left edge for passive buzzer volume (top loudest, bottom silent;
  audio ticks on drag). Both sliders respect screen orientation.
- On-screen touch buttons (Wi-Fi survey and hotspot) provide immediate
  inverted-box visual feedback and acoustic click on contact, with clear
  starting/stopping state indications. Touch regions and sliders are scoped in
  page space across all four screen orientations.
- Hold BUTTON A about 2 s to enter low-power sleep; hold BUTTON A
  or B about 1 s to wake up.
- Hold BUTTON A about 1 s for a PCM dump when the image
  was built `--features mic` (default image leaves mic off).
- Passive buzzer on GPIO42 is driven via LEDC low-speed Timer 3 / Channel 7 at
  2 kHz with audible key clicks on button navigation and touchscreen actions.

The default build is unified (`c153`, `touch`, `panel`, `sleep`, `radio`,
`orient`), auto-detecting PaperMono (`C153`) vs PaperMono-Lite (`C153-Lite`)
at boot. For a minimal-footprint image with all `C153` driver crates pruned at
compile time, build with `--no-default-features --features lite`.
The `mic` feature is opt-in.

`orient` enables BMI270-driven page rotation (portrait / landscape
and 180° flips). Cards redraw upright for the hold using OTP partial
refreshes. After ten partials, the next monochrome redraw performs a
full clearing refresh, including status and orientation updates on the
same card. The first monochrome redraw after tones also uses a full
refresh. CDC prints `imu pose=` with raw XYZ. On `C153-Lite`,
USB-C down is −X. Without `orient`, the UI stays
USB-C-down portrait.

If a refresh fails, USB serial reports `panel_error`. Use BUTTON A or B
to navigate to another card. A successful monochrome redraw after a panel
failure uses a full refresh to rebuild the baseline.

First-time toolchain and snapshot:
[docs/getting-started.md](../../docs/getting-started.md).

On `C153`, each LoRa operation starts with about half a second of power
settling and reset before the radio becomes ready. The antenna control
stays enabled throughout the operation and is disabled at shutdown.

## Card walk and lamp

### Step 1: Is the port free?

Only one `monitor` at a time. Ctrl-C an old listen. Do not
`kill -9`.

```shell
cargo xtask detect-connected
```

You should see an Espressif `303a:1001` path. If you do not,
and you already killed a listen the hard way, unplug USB-C and
plug it back in once.

### Step 2: Build and flash

Hold the red power button about 2 s until it blinks
(download), then:

```shell
. $HOME/export-esp.sh
# PaperMono (`C153`) default:
cargo xtask build-fw embassy-debug
# Or PaperMono-Lite (`C153-Lite`):
cargo xtask build-fw embassy-debug --no-default-features --features lite
cargo xtask flash-app \
  --image target/xtensa-esp32s3-none-elf/release-fw/embassy-debug.bin \
  --yes
```

If your backup was a named capture (`--name SLUG`) instead of
`--as-original`, pass `--capture SLUG`. Short-press red to leave
the bootloader, then:

```shell
cargo xtask monitor
```

Ctrl-C when you are done. Do not `kill -9`.

### Step 3: What you should see

Glass: Ferris, then `papermono-rs`, then the button / lamp
hint. CDC:

```text
simple-debug: hello t=0 image=embassy-debug sku=C153-Lite …
simple-debug: scene=splash
simple-debug: hb t=12 btn_a=1 btn_b=1
```

`hello` repeats every 10 s. Host check on a quiet capture:
`cargo xtask vet-idle-log --input idle-embassy.log --image
embassy-debug`.

### Step 4: Change cards

Short-press BUTTON B. The glass walks forward: splash → lora_scan
(tap `[ START SCAN ]` to sweep 104 US915 channels for energy and packets) →
lora (tap `[ TX PING ]` for one 915 MHz burst or `[ LISTEN RX ]` for
up to 60 s sniffer window) → nfc (tap `[ POLL TAG ]` for ISO14443-A UID
reading and smart card authentication testing) → wifi hotspot (tap
`[ START HOTSPOT ]` for SSID `PaperMono-AP`, password `mono2026`, URL
`http://192.168.4.1/`) → wifi survey (tap `[ START SURVEY ]` for 2.4 GHz
channel occupancy) → bluetooth (BLE peripheral pairing with 6-digit PIN
passkey and status) → legend (pinout, touch rails, sleep instructions, live
battery gauge) → shapes (procedural 3-degree Koch snowflake with
benchmark) → tones → targets, then wrap. Survey and hotspot cannot run
together: starting one stops the other. BUTTON A walks the other way.
The hotspot uses a 16.5 dBm driver ceiling on C153 and C153-Lite. Physical
RF output has not been measured with this firmware.
CDC prints `scene=`, `snowflake us=`, `wifi_survey`, `wifi_ap`,
`wifi_http`, `nfc_tag`, `nfc_app`, `lora_tx`, `lora_rx`, `lora_scan`,
`lora_control`, `lora_session`, and `lora_metrics`.

On PaperMono (`C153`), each ping, listen window or scan sweep starts and
ends a radio session. Antenna control stays high throughout that
operation. Serial `lora_control` records show output mode, push-pull
drive, latch and sampled level, followed by a `lora_session` summary.
A successful ping has startup, pre-TX and shutdown confirmations
(`n=1`, three checks). RX and scan sessions have two lifecycle checks.
If confirmation or cleanup fails, both radio cards display
`RADIO ERROR - CHECK SERIAL`; the serial warning identifies the failed
phase and available evidence. TX is blocked until a new session
confirms shutdown and then restores readiness. A digital confirmation
does not measure
the antenna or RF path.

On the LoRa card, `[ LISTEN RX ]` starts a receive window and changes to
`[ STOP RX ]`. Tap it to end listening early; Button A or B also stops the
window. GPIO4's active-low touch edge is latched during the radio operation,
so a brief tap is not lost between polls. The channel scanner's `[ STOP SCAN ]`
uses the same edge latch.

The ping has a 300 ms hardware TX limit. If the chip times out or a read
fails, the card shows a radio error and serial records a warning. Listening
and scanning report only successful signal/FIFO reads. `lora_metrics` reports
half-dBm RSSI and quarter-dB SNR as scaled integers, alongside the existing
whole-unit `lora_rx` line. Corrupt packets do not count as received packets.

### Step 5: Slide the lamp

On any card, slide a finger along the right edge. Top of the
glass is brighter; USB-C is dimmer. CDC prints `lamp=`.

### Step 6: Sleep and wake

On any card, hold BUTTON A about 2 s. The frontlight and red power LED turn
off, and the glass displays "sleeping, press A or B for 1 second to restart".
Hold BUTTON A or B about 1 s to wake up; the lamp and red LED turn back on and
the prior card is restored.

## Optional build settings

Use the same button gestures with `sleep-cpu-powerdown`. The
`ble-modem-sleep` feature lets the BLE controller sleep between its own
events. Wi-Fi flash placement is a separate HAL build setting that frees
internal RAM. Build the variant for your board using the
[Embassy build settings](../../docs/dependencies.md#optional-embassy-build-settings).
See the [C153 bench observations](../../.agents/skills/m5stack-papermono-hardware/references/measure.md#c153-embassy-bench)
for the measured results and their test conditions.

## C153 unattended bench

### Step 1: Build the bench image

```shell
PAPERMONO_BENCH=1 ESP_HAL_CONFIG_PLACE_WIFI_FAST_PATH_IN_FLASH=true \
  cargo xtask build-fw embassy-debug --features bench,ble-modem-sleep
```

The bench starts when the image includes `bench`, the build sets
`PAPERMONO_BENCH=1`, and the board identifies as `C153`. This image includes
CPU retention for light sleep and runs with BLE modem sleep and the Wi-Fi
fast path placed in flash.

### Step 2: Capture and write the application

Hold the red button until the LED blinks, then release it. Use the tty for
this board in both commands.

```shell
cargo xtask backup-factory-firmware --port /dev/ttyACM0 --name before-bench
cargo xtask flash-app --port /dev/ttyACM0 --capture before-bench --yes --boot \
  --image target/xtensa-esp32s3-none-elf/release-fw/embassy-debug.bin
```

The factory write verifies before the watchdog restart attempt. If the guard
skips the restart or the board stays in download mode, short-press the red
button once to start the written image. Open the monitor when USB returns.

```shell
cargo xtask monitor --port /dev/ttyACM0 --for 240
```

### Step 3: Read the results and check coexistence

Look for `hello image=embassy-debug sku=C153` and `bench phase=` lines.
The image times normal panel paints, runs five 250 ms RTC sleeps in each
retention state, then listens and scans with LoRa. The heartbeat replays
the results across USB reconnects during the same boot.

After its passive Wi-Fi survey, the image serves the WPA2 hotspot for up
to three minutes. Join `PaperMono-AP` with `mono2026` from a spare adapter
or a phone. Request `http://192.168.4.1/` and compare `wifi.requests` in
the JSON to `wifi_http` on the monitor. The Bluetooth card shows the
passkey while you pair a phone or PC and read the encrypted token.
At `bench phase=done`, look for the splash and another heartbeat.

Agent flash contract: [AGENTS.md](AGENTS.md).
