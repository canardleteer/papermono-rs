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
stays enabled throughout the operation and is verified low at shutdown.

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
`--as-original`, pass `--capture SLUG`. You can add `--usb-reset`
to enter download mode from a running app over USB. Add `--boot`
to request a restart after the factory write verifies. If the board
stays in download mode, short-press red to start the written image.
Open the monitor when USB returns.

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

Short-press BUTTON B to move forward through the cards. From the splash,
PaperMono (`C153`) shows MeshCore Listen, MeshCore Test, and NFC, then both
models show Wi-Fi Hotspot, Wi-Fi Survey, Bluetooth, Legend, Shapes, Tones,
and Targets. BUTTON A moves the other way. On Wi-Fi Hotspot, join
`PaperMono-AP` with `mono2026` and open `http://192.168.4.1/` after tapping
**Start Hotspot**. Tap **Start Survey** on Wi-Fi Survey to see channel
occupancy and nearby access points. Starting a survey stops the hotspot.
The hotspot uses a 16.5 dBm driver ceiling. On NFC, tap **Poll Tag** and
hold an ISO14443-A card against the enclosure to read its identity.

On Bluetooth, **Ready to pair** means PaperMono is advertising. Connect
from a phone or PC and enter the passkey shown on the panel. Tap
**Disconnect** to close the active connection. A quick disconnect returns
to **Ready to pair** in one paint. If teardown takes at least 500 ms, the
card can show **Disconnecting** while advertising restarts. When a saved
bond reconnects in the same boot, read the encrypted token and check for
`pair state=bond_encrypted` on USB.
`pair_paint` reports each completed Bluetooth frame and its OTP mode.

To check the MeshCore cards on PaperMono (`C153`):

1. **Listen for packets.** Open **MeshCore Listen** and tap **Start Listen**.
   The radio listens on 910.525 MHz, 62.5 kHz, SF7, CR 4/5, for up to
   60 seconds. USB reports packet counts and RSSI/SNR as packets arrive.
   The card shows the totals and the latest signal readings when it ends.
   The listen window sends zero packets.
2. **Send an announcement.** Open **MeshCore Test** and tap **Start Test**.
   A MeshCore peer on the same profile may see a direct, signed
   `PaperMono` advert. The card accepts directed, single-target TRACE
   pings for 60 seconds. A matching ping can produce one reply.
3. **Stop a window.** Tap **Stop Listen** or **Stop Test** briefly,
   or use BUTTON A or B to navigate away. Look for `meshcore ... event=end`
   with `parked=1` and `lora_session ... cleanup=ok`. If the card shows
   **Radio fault**, check `lora_boot` and `lora_fault` for the operation
   and reason. The antenna-control readings verify the switch state.
4. **Run the same check from USB.** Stop the monitor first so the command
   can claim the port. Run `cargo xtask meshcore-check` for passive receive.
   Add `--active` to follow listening with one advert and up to three
   Direct Pings to recent peers with verified adverts and distinct
   prefixes. USB reports replies or timeouts. Press Ctrl-C to request Stop.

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
retention state, then runs a passive MeshCore listen. The heartbeat replays
the results across USB reconnects during the same boot.

After its passive Wi-Fi survey, the image serves the WPA2 hotspot for up
to three minutes. Join `PaperMono-AP` with `mono2026` from a spare adapter
or a phone. Request `http://192.168.4.1/` and compare `wifi.requests` in
the JSON to `wifi_http` on the monitor. The Bluetooth card shows the
passkey while you pair a phone or PC and read the encrypted token.
At `bench phase=done`, look for the splash and another heartbeat.

Agent flash contract: [AGENTS.md](AGENTS.md).
