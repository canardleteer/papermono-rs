# Getting started

Fresh-start guide for this repository: verifying host tooling, configuring
the Xtensa toolchain, creating a device snapshot, and running firmware images.

Read [SAFETY.md](SAFETY.md) before flashing or probing. Snapshot instructions
appear in [firmware-snapshot-management.md](firmware-snapshot-management.md).
Detailed operational contracts for each firmware image reside in their
respective directories.

```mermaid
flowchart TD
  safety[Read SAFETY and snapshot how-to]
  host[Host verify: test clippy fmt]
  xtensa[espup plus export-esp.sh]
  snap[backup-factory-firmware named capture]
  simple[Path A: simple-debug]
  embassy[Path B: embassy-debug]
  safety --> host
  host --> xtensa
  xtensa --> snap
  snap --> simple
  snap --> embassy
  simple --> listenA[flash-app then short-press then monitor]
  embassy --> listenB[flash-app then short-press then monitor]
```

## Four rules

In the order you are most likely to regret breaking them:

1. **Preserve the factory image before flashing.** Avoid full-chip erase commands
   or `espflash erase-flash`. While the ESP32-S3 MAC is in factory eFuses and
   ESP-IDF will auto-calibrate RF into NVS if erased, backing up the flash
   preserves the stock partition geometry, factory demo image, and device state
   without needing vendor downloads. Dump the measured flash length (16 MB on
   Lite hardware) with `cargo xtask backup-factory-firmware` before flashing.
2. **Do not invent an e-paper waveform.** Use panel OTP sequences directly.
   Execute a full refresh after roughly ten partial refreshes to avoid
   permanent ghosting. Full constraints appear in [SAFETY.md](SAFETY.md).
3. **Park IP2315 off the system I2C bus except during active charge transactions.**
   Leaving the battery controller on the bus risks locking I2C communication at
   low battery voltages.
4. **Download mode is entered via a power-button hold.** Hold the power button for
   approximately two seconds until the red indicator flashes. GPIO0 and GPIO3
   serve as reset strapping pins. GPIO45 and GPIO46 carry PDM microphone signals
   rather than power latch controls.

The hazard summary is documented in [SAFETY.md](SAFETY.md). Open measurements
are tracked in [not-yet-confirmed.md](not-yet-confirmed.md), with crate
evaluations in [CRATES.md](CRATES.md).

All host-side device interaction runs exclusively through `cargo xtask`.

## The workspace (host, no special toolchain)

Use the Rust compiler declared by the host packages. The
[validation guide](dependencies.md#reproduce-host-verification) points to
the manifests and the CI toolchains.

```shell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
```

These commands exercise `crates/*` and host tooling on standard host rustc
without requiring embedded targets or attached hardware. Firmware targets are
excluded from the default members list to prevent cross-compilation errors
during host testing. Once the Xtensa toolchain is set up, `cargo xtask ci`
runs the full checks. The dependency guide describes the local and GitHub
Actions commands. [Reproduce host verification](dependencies.md#reproduce-host-verification).

## The firmware (Xtensa)

`firmware/simple-debug` and `firmware/embassy-debug` target
`xtensa-esp32s3-none-elf`, requiring the Espressif toolchain fork. While
`simple-debug` employs blocking `esp-hal` primitives, `embassy-debug` runs the
async Embassy runtime. Set `ESPUP_TOOLCHAIN_VERSION` to the value in the
[CI workflow](../.github/workflows/ci.yml), then install the tools from the
repository root. `rustc +esp --version` prints the installed release.

```shell
cargo install espup --locked
cargo install espflash --locked
espup install --targets esp32s3 --toolchain-version "$ESPUP_TOOLCHAIN_VERSION"
. "$HOME/export-esp.sh"
rustc +esp --version
```

Build outputs are saved to `target/xtensa-esp32s3-none-elf/release-fw/`
alongside binary image payloads. Linker notices regarding read-write-execute
segments represent normal `esp-hal` behavior.

Manual builds without xtask can be performed with:

```shell
cargo +esp build -p simple-debug-fw --profile release-fw --locked \
  --target xtensa-esp32s3-none-elf -Zbuild-std=core,alloc
```

### Snapshot first

Create a backup once per device before invoking `flash-app`. Hold the red power
button for two seconds until it blinks, then execute:

```shell
# Save as unit original (recommended for factory stock):
cargo xtask backup-factory-firmware --as-original

# Or save as a named capture:
cargo xtask backup-factory-firmware --name my-unit
```

`flash-app` checks for an original or named capture bound to this device before
proceeding. If you copied an original snapshot from another workspace, `--force`
can bypass that identity check only when every local original matches the live
flash size and agrees on factory offset and size. It still writes only the
`factory` partition and validates the image. Do not combine `--force` with
`--capture`. If multiple Espressif devices
are connected, specify the target port with `ESPFLASH_PORT`.

### Path A — without Embassy (`simple-debug`)

`simple-debug` provides proof-of-life verification using blocking `esp-hal`
routines. It streams a heartbeat and button events over the CDC interface
while keeping the display inactive. The firmware defaults to `C153`; build
`C153-Lite` with `--no-default-features --features lite`. Both profiles verify
pins at compile time.

```shell
. $HOME/export-esp.sh

# Build the default PaperMono (C153) image:
cargo xtask build-fw simple-debug

# Or build PaperMono-Lite (C153-Lite):
cargo xtask build-fw simple-debug --no-default-features --features lite

cargo xtask flash-app \
  --image target/xtensa-esp32s3-none-elf/release-fw/simple-debug.bin \
  --yes
cargo xtask monitor
```

If you saved a named capture (`--name my-unit`) instead of `--as-original`,
pass `--capture my-unit` to `flash-app`.

The output stream contains repeating `hello`, `git`, `gpio`, and `hb` lines.
Pressing buttons produces instantaneous edge notifications. For logging
analysis, run `cargo xtask vet-idle-log --input idle-simple.log`. Details on
message structure are covered in
[firmware/simple-debug/README.md](../firmware/simple-debug/README.md).

### Path B — with Embassy (`embassy-debug`)

`embassy-debug` activates async board drivers. Standard builds enable touch
interaction, panel rendering, orientation tracking, and button sleep/wake,
presenting a Ferris splash on boot and allowing navigation across test cards
with hardware buttons. Frontlight brightness and buzzer volume adjust via edge
swipes, and touch buttons provide immediate visual highlight feedback.

The firmware defaults to PaperMono (`C153`), including ST25R3916 NFC and Stamp
LoRa-1262 (SX1262) support. Build PaperMono-Lite (`C153-Lite`) with
`--no-default-features --features lite` to compile those drivers out.

```shell
. $HOME/export-esp.sh

# Build the default PaperMono (C153) image:
cargo xtask build-fw embassy-debug

# Or build PaperMono-Lite (C153-Lite):
cargo xtask build-fw embassy-debug --no-default-features --features lite

cargo xtask flash-app \
  --image target/xtensa-esp32s3-none-elf/release-fw/embassy-debug.bin \
  --yes
cargo xtask monitor
```

If you saved a named capture (`--name my-unit`) instead of `--as-original`,
pass `--capture my-unit` to `flash-app`.

Stop monitoring with standard interrupt signals (Ctrl-C). Unattended operation
generates periodic heartbeats and splash events. Detailed card operations and
CDC definitions are described in
[firmware/embassy-debug/README.md](../firmware/embassy-debug/README.md).

For opt-in CPU power-down, BLE modem sleep, and Wi-Fi flash placement,
use the [Embassy build settings](dependencies.md#optional-embassy-build-settings).

Monitoring requires proper usbfs udev permissions. Recapturing over native CDC
should rely on manual reset rather than serial control lines.

## Troubleshooting

Common configuration issues:

| Symptom | Cause |
| --- | --- |
| `rustc 1.x is not supported … esp-hal` | Install Xtensa Rust 1.100 using the `espup install` command above |
| `linker 'xtensa-esp32s3-elf-gcc' not found` | The environment file was not sourced. Run `. $HOME/export-esp.sh` |
| `QinHeng` / `1a86:55d3` refused | The connected device is not an Espressif native USB node |
| `flash-app` wants a matching snapshot | Use a matching snapshot, or `--force` for a copied original only when all local originals match live flash size and agree on factory geometry |
| Flash succeeded, glass / CDC unchanged | The target remained in bootloader mode; short-press the power button |
| `monitor` silent on stock factory demo | Official factory demo firmware ([M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo)) does not output `simple-debug:` text lines |
| `monitor` cannot claim usbfs | Confirm udev rules are active and your user belongs to dialout |
| `cannot find module or crate xtensa_lx` | The active target is not Xtensa; invoke builds via `cargo xtask build-fw` |
| `failed to load manifest … library/std` | The toolchain installation was incomplete; reinstall via espup |

Verify workspace dependencies against the locked configuration:

```shell
cargo metadata --locked --format-version 1 --no-deps
```

## Cross-model flashing

PaperMono (`C153`) and PaperMono-Lite (`C153-Lite`) share common electronics:
ESP32-S3R8 SoC, 16 MB flash, SSD1677 OTP e-paper panel, FT6336G touch controller,
M5PM1 PMIC, M5IOE1 expander, BMI270 IMU, RX8130CE RTC, buttons, buzzer, and
frontlight PWM boost.

- The Lite-only image uses the shared peripherals and leaves NFC and LoRa
  unpowered on `C153`.
- The unified Embassy image detects `C153` through the ST25R3916 identity
  probe. On `C153-Lite` it skips the NFC and LoRa cards and leaves their
  GPIOs undriven.
- Both SKUs use USB VID:PID `303a:1001` in ROM download mode. Use the product
  label to identify the SKU.

## Layout

| Path | Purpose |
| --- | --- |
| [`crates/m5stack-papermono-lite`](../crates/m5stack-papermono-lite) | Shared board pin definitions across PaperMono models |
| [`crates/m5stack-papermono`](../crates/m5stack-papermono) | Peripheral definitions specific to the standard PaperMono SKU |
| [`crates/papermono-log`](../crates/papermono-log) | Host-tested USB-Serial/JTAG line formatting parser |
| [`crates/ssd1677-otp`](../crates/ssd1677-otp) | SSD1677 e-paper controller OTP driver |
| [`crates/m5pm1`](../crates/m5pm1) | M5PM1 power controller register definitions and PWM helpers |
| [`crates/m5ioe1`](../crates/m5ioe1) | M5IOE1 expander and charger bus isolation gate |
| `firmware/simple-debug` | Blocking test application package for early bring-up |
| `firmware/embassy-debug` | Async Embassy demonstration image with interactive cards |
| `host/papermono-host/` | Host automation library covering flashing and device monitoring |
| `xtask/` | CLI entry point dispatching host subcommands |
| `developer-data/` | Gitignored directory holding per-device firmware snapshots |

Command summaries appear in the root [README.md](../README.md#cargo-xtask), with
detailed flag specifications located in the project documentation.

## Hardware documentation

Hardware details reside in the hardware documentation collection,
detailing power topologies, display timings, digitizer mappings, SKU
variations, and verified component measurements. Datasheet citations and
peripheral registers are referenced in [DATASHEETS.md](DATASHEETS.md).

## Read LoRa session results on PaperMono

1. **Open the LoRa card.** After starting the Embassy image, short-press
   BUTTON B to reach `lora`. Tap `[ TX PING ]` for one configured packet
   or `[ LISTEN RX ]` for the receive window. While listening, the control
   reads `[ STOP RX ]`; tap it to stop early. PaperMono-Lite skips these
   cards because its radio hardware is absent.
2. **Read the result.** A successful ping reports `lora_tx status=ok` and
   `lora_session n=1 attempts=1 checks=3 failures=0 cleanup=ok` on serial.
   A received packet reports `lora_rx freq=... rssi=... snr=... len=...`
   and a `lora_session` with two checks. `lora_control` shows high antenna
   control during startup and pre-TX, then low during shutdown. Mode and
   drive both read `1`.
3. **Respond to a failed confirmation.** If the card shows
   `RADIO ERROR - CHECK SERIAL`, read the warning's phase and reason.
   A mismatch or bus error blocks transmission and starts cleanup.
   A later tap starts a new session; it must confirm readiness before
   transmission can resume. Control readback does not establish RF-path
   performance.

See [C153 LoRa observations](../.agents/skills/m5stack-papermono-hardware/references/measure.md#lora)
for the scope of the hardware checks.
