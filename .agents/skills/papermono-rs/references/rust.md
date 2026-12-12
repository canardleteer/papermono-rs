# Rust software paths

Hardware stays in
[`m5stack-papermono-hardware`](../../m5stack-papermono-hardware/SKILL.md).
This page is how to drive that hardware from **Rust** in this
repository. Command catalog: [xtask.md](xtask.md). Crate rules:
[`docs/API-RULES.md`](../../../../docs/API-RULES.md). Verdicts:
[`docs/CRATES.md`](../../../../docs/CRATES.md).

Two stacks are valid. In-tree images are **`no_std` / `esp-hal`**:

| Stack | When |
| --- | --- |
| `no_std`: `esp-hal` + `esp-rtos` / Embassy | Bare-metal async; this repo’s default |
| `std`: `esp-idf-hal` + `esp-idf-svc` | Share ESP-IDF drivers with vendor C++ |

Encode the
[pin-map](../../m5stack-papermono-hardware/references/pin-map.md)
in `m5stack-papermono-lite` / `m5stack-papermono`. Chip drivers
(`m5pm1`, `m5ioe1`, `ssd1677-otp`) stay MCU-agnostic. Adopt a
crates.io driver only with a recorded verdict in
[`docs/CRATES.md`](../../../../docs/CRATES.md).

Do not mix this page with PlatformIO / `idf.py`. Those trees are
wiring evidence in
[cpp-platformio.md](../../m5stack-papermono-hardware/references/cpp-platformio.md).
USB/flash:
[flashing.md](../../m5stack-papermono-hardware/references/flashing.md).
Observed silicon:
[measure.md](../../m5stack-papermono-hardware/references/measure.md).

## Host toolchain (`cargo xtask`)

Use the [dependency guide](../../../../docs/dependencies.md) for build and
validation toolchains. The firmware's `radio` feature enables the BLE
crypto drivers. Seed the Embassy RNG from HAL TRNG with the ADC entropy
source enabled. Release the TRNG and ADC source before wireless startup.

USB-C is Espressif USB-Serial/JTAG (`303a:1001`), not a QinHeng
CH343. Download is a power-button hold (~2 s until the red LED
blinks). `cargo xtask` refuses `1a86:55d3` **before** opening a
port. Full catalog and USB lock: [xtask.md](xtask.md).

`papermono-host` talks through the **`espflash` library**. Never
`espflash flash`. Never `erase-flash`. There is no Cargo `runner`.

Do not open a port unless a human asked.

### One-time install

Follow [Xtensa setup](../../../../docs/getting-started.md#the-firmware-xtensa).
`build-fw` packages with host-only `save-image --flash-size 16mb`.
It validates the application format and checks the 15 MiB factory
partition. Cargo metadata resolves the target directory for the ELF and
application image. Live users need `dialout`.
`monitor` also needs the
[usbfs udev rule](xtask.md#usbfs-udev-for-monitor).

### `no_std` (`esp-hal`) — Cargo

Target: `xtensa-esp32s3-none-elf`.

```shell
. $HOME/export-esp.sh
cargo xtask build-fw simple-debug  # C153 default
cargo xtask build-fw embassy-debug # C153 default
# C153-Lite: add --no-default-features --features lite
```

`save-image` refuses an `esp-hal` ELF without
`esp_bootloader_esp_idf::esp_app_desc!()`. Do not `--merge`.
Lite factory is `0x10000`. After `flash-app`, short-press red.

Ship a **16 MB-aware** table. Do not assume arbitrary partition
offsets or 32 MB geometry.

### Embassy build options and timing

`sleep-cpu-powerdown` uses the HAL's CPU retention in the existing Button A
light-sleep flow. `ble-modem-sleep` configures the BLE controller at startup.
Both features are off by default. Build and link each feature separately
and together for C153 and C153-Lite to check memory layout. Use separate
`CARGO_TARGET_DIR` values to compare HAL Wi-Fi fast-path placement.
[Build commands](../../../../docs/dependencies.md#optional-embassy-build-settings).

Heartbeat, Legend battery refresh, and IMU scheduling use Embassy
monotonic time. Sample only once after a slip and resume the periodic
cadence. The same timing arithmetic is checked on the host by
[`embassy_timing.rs`](../../../../xtask/tests/embassy_timing.rs).

## Datasheet catalog vs crates

| Catalog id | Crate | Notes |
| --- | --- | --- |
| `ssd1677` | `ssd1677-otp` | OTP-Demo `OtpRefresh`. No `0x32` LUT |
| `m5pm1` | `m5pm1` | Registers + PWM0. Board nets stay in the BSP |
| `m5ioe1` | `m5ioe1` | GPIO banks + IP2315 gate typestate |
| `ft6336g` | BSP `touch` | Public PDF has no map. M5GFX decode only |
| `bmi270` | BSP `imu` | `CHIP_ID`, 8 KiB config upload, acceleration sampling, and orientation |
| `ip2315` | BSP / firmware | Park via `m5ioe1` except a gated sit |

## Crates vs parts

| Part | Crate | Notes |
| --- | --- | --- |
| Shared pins / SKU | `m5stack-papermono-lite` | This repo. Core pin map and `BoardModel` runtime profile |
| C153 radios | `m5stack-papermono` | NFC + LoRa add-on. Compiled in unified builds, pruned with `--no-default-features --features lite` |
| SSD1677 OTP | `ssd1677-otp` | Not crates.io `ssd1677`. Dedicated panel OTP driver |
| M5PM1 | `m5pm1` | PWM0 is G3. PWM1 is unused on this SKU |
| M5IOE1 | `m5ioe1` | Board `0x4F`. Park IP2315 on `PYG11` |
| CDC lines | `papermono-log` | Host-tested grammar for both images |

## Board profile runtime detection and pruning

The manifests default to C153. `embassy-debug` includes `c153`,
`touch`, `panel`, `sleep`, `radio`, and `orient`; `simple-debug`
defaults to `c153`. Both packages support
`--no-default-features --features lite` for C153-Lite. Runtime
board detection in Embassy lets one C153-capable image skip radio
cards on Lite:

- Cold boot probes the ST25R3916 NFC IC identity at I2C address `0x50`
  (following the `M5PaperMono-UserDemo` `Hal::detectBoardVariant` discriminator).
- On PaperMono (`C153`), the NFC and LoRa drivers are energized and probed,
  and the 11-card UI carousel is loaded.
- On PaperMono-Lite (`C153-Lite`), the board model is recorded as
  `BoardModel::PaperMonoLite`. All radio GPIOs are left completely quiescent
  and floating; the UI automatically bypasses the radio cards.
- To produce a minimal-footprint binary with radio drivers pruned at compile
  time, build with `--no-default-features --features lite`.

## Wi-Fi / BLE in embassy-debug

The default C153 Embassy image enables `radio`. Cards: BLE
passkey (`PaperMono`), Wi-Fi channel survey, WPA2 SoftAP
(`PaperMono-AP` / `mono2026`, `192.168.4.1`, DHCP + JSON
HTTP). Survey ↔ SoftAP mutually exclusive. Same-card status and orientation
redraws use OTP Partial only within the shared ten-partial budget; the next
monochrome update uses MonoFull when due or without a mono baseline.
The old same-card exemption has been removed. Agent workflows:
[firmware/embassy-debug/AGENTS.md](../../../../firmware/embassy-debug/AGENTS.md).
Crate verdicts: [`docs/CRATES.md`](../../../../docs/CRATES.md)
(**Radio**). Silicon: hardware
[measure.md](../../m5stack-papermono-hardware/references/measure.md).

Opt-in `--features orient`: BMI270 page rotation (sticky-rs
policy). Lite axis map: USB-C down = −X (see sensors.md).
Same-card remaps honor the ten-partial refresh budget; navigation uses
A release / B press edges with 3-sample IMU hysteresis
([embassy-debug/AGENTS.md](../../../../firmware/embassy-debug/AGENTS.md)).

## SX1262 wrapper and diagnostics

`sx1262-phy` is a host-testable `no_std` wrapper around `lora-phy`
and `lora-modulation`. See its [Cargo manifest](../../../../crates/sx1262-phy/Cargo.toml)
for the shared pin. Default and LoRaWAN features are disabled. Registry
publication requires a separate package review. Upstream validates and
programs modulation with the Semtech LDRO
table and masked bandwidth workaround. Catalog `sx1262` Rev 2.2 §13.4.5.2
“LoRa Modulation Parameters” and §15.1.2 “Workaround” govern the chip. Chip I/O
awaits async `SpiDevice`, BUSY input and caller-supplied async delay.
`release` returns those resources and hooks without I/O; shutdown is explicit.
Repeated active startup preserves configuration and counters. Firmware keeps
synchronization outside the chip crate and composes NSS with `ExclusiveDevice`.
Its SPI lease converts the stored idle mode to esp-hal Async for each session
and restores it on Drop, because Async cannot live in the shared static mutex.

BUSY uses a 100 ms delay budget, polling every millisecond, with a one-us
post-NSS settling delay. Scheduler latency is additional. Await each sequence
to completion; cancellation requires restoring NSS and shutdown/startup.
Managed RX rejects CRC/header failures before FIFO, acknowledges observed IRQs,
wraps FIFO offsets and applies timed-RX RTC cleanup. Fractional RSSI/SNR uses
`lora_metrics`; whole-unit CDC formats remain stable. Genuine read failures
warn and trigger cleanup. Ping programs its 300 ms budget into hardware TX.

The TX guard checks readiness and permission on every attempt, then
fresh hardware on attempts 1, N+1, 2N+1. It protects raw `SetTx` too.
Unknown commands and continuous-carrier operations are unsupported.
Initial N is one; failure restores one. Twenty/forty needs deliberate
configuration and hardware evidence. Serial `lora_control` warnings and
`lora_session` totals are host-parsed by `papermono-log` and the host
library. Crate verdict: [CRATES.md](../../../../docs/CRATES.md).
