# firmware/

Xtensa images. `simple-debug` and `embassy-debug` are workspace
members, **not** default-members. Host `cargo test` must not
compile them. Root rules still apply: [AGENTS.md](../AGENTS.md).
Board contract:
[m5stack-papermono-hardware](../.agents/skills/m5stack-papermono-hardware/SKILL.md).

Human how-to (what the image does, numbered flash / listen
steps) lives in each package `README.md` and
[docs/getting-started.md](../docs/getting-started.md). Keep
live-ask, envelope, named constants, and silicon notes here.

Do not `idf.py flash`, `espflash flash`, or `erase-flash` from this
tree. Host I/O stays `cargo xtask`. `build-fw` then `flash-app`
(`factory` at `0x10000` on Lite). Do not add a Cargo `runner`.
Xtensa rustflags `-Tlinkall.x` live in `.cargo/config.toml`.

## Packages

Keep Xtensa packages out of `default-members`. rust-analyzer
excludes `simple-debug-fw` and `embassy-debug-fw`.

| Path | Stack | First SKU | Status |
| --- | --- | --- | --- |
| `simple-debug/` | blocking `esp-hal` | `C153` default, `C153-Lite` via `--no-default-features --features lite` | Member. USB-Serial/JTAG hello / hb / edge. No I2C / EPD / latch |
| `embassy-debug/` | `esp-hal` + Embassy | Unified `C153` + `C153-Lite` auto-detecting, pruned Lite via `--no-default-features --features lite` | Member. `image=embassy-debug`. Default `c153` + `touch` + `panel` + `sleep` + `radio` + `orient`. `mic` opt-in. Auto-detects C153 vs C153-Lite at boot via ST25R3916 I2C probe; filters UI cards dynamically. |

`esp-idf-hal` remains a valid stack (hardware skill `rust.md`); it
is not a first image. Default builds are unified and safe:
`embassy-debug-fw` compiles full driver support and auto-detects
board SKU at boot. If executed on a PaperMono-Lite (`C153-Lite`),
unpopulated radio GPIOs are left completely quiescent and floating,
and the UI carousel dynamically presents an 8-card walk without
unpopulated hardware. Passing `--no-default-features --features lite`
prunes `C153` drivers at compile time for a smaller binary.
SKU split: [crates/AGENTS.md](../crates/AGENTS.md).

Envelope for the default builds:

- Safe radio discovery: on Lite, radio pads stay quiescent and floating;
  NFC and LoRa cards are dynamically omitted
- No waveform LUT (OTP first)
- GPIO45/46 are PDM, not a power latch
- Park IP2315 off the system I2C bus except a gated charge
  transaction
- GPIO0 and GPIO3 are straps (M5PM1 `BOOT_OUT`, BUTTON B /
  `USER_KEY2`)

Packing (one flash, many safe probes) is a root rule:
[AGENTS.md](../AGENTS.md#pack-one-flash). Do not treat this
file as the only copy.

## Compiler and crypto stack

Both examples require Xtensa Rust 1.100. Use the published ESP HAL 1.3.0
and RTOS 0.5.0 family, including `esp-radio` 1.0.0-rc.0. TrouBLE and Embassy
crypto use full revision pins in the manifest. See
[dependencies.md](../docs/dependencies.md).

`radio` alone enables the software AES-128 ECB, AES-128 CMAC and P-256
ECDH drivers and one ChaCha12 RNG registration. Seed before BLE startup
from HAL `Trng` with `TrngSource`, then drop the TRNG and its temporary
ADC entropy source before starting wireless hardware. Unseeded crypto RNG
access must panic explicitly. Keep bonds in RAM and preserve CDC/GATT/UI
behavior. The shared glue is tested by `xtask/tests/radio_crypto.rs`.

Apply the shared Wi-Fi ceiling of 16.5 dBm after the controller starts and
after each station or SoftAP mode change. Confirm the driver accepted the
limit before marking the hotspot active. The hardware skill records the
[RF source and verification scope](../.agents/skills/m5stack-papermono-hardware/references/sources.md#wi-fi-transmit-power).

## LoRa sessions

The C153 path uses `sx1262-phy` via BSP re-exports and `RadioHooks`.
Lend system I2C only during startup, shutdown and scheduled TX checks.
Keep the existing on-demand ping, receive-window and sweep lifetimes.
One active wrapper also supports sustained operation without antenna
control changes between packets, standby or channel changes.
Startup follows the current PaperMono LoRa tutorial's rail-first
200 ms wait, 100 ms reset assertion and 200 ms after release, then
BUSY readiness. These timings have host mock coverage; C153 physical
confirmation of the delay values remains open. A normal C153
receive session on 2026-10-02 confirmed startup/high and shutdown/low antenna
readbacks, `checks=2 failures=0 cleanup=ok`, and one received packet; it does
not confirm reset timing, failure recovery, or TX behavior. See the hardware
[measurement ledger](../.agents/skills/m5stack-papermono-hardware/references/measure.md).

Initial verification interval is one. Failures emit typed `lora_control`
warnings, invalidate readiness and run cleanup; `lora_session` totals
include lifecycle checks. Both radio cards surface errors. Chip transfers use
async SPI and cooperative BUSY polling. Compose NSS with
`embedded-hal-bus::ExclusiveDevice`; keep caller access for recovery after a
cancelled transfer. Await each command sequence before observing stop requests.
During RX and scanning, arm the active-low GPIO4 falling edge while the UI task
is inside the radio operation; clear it after cleanup so a short `[ STOP RX ]`
or `[ STOP SCAN ]` touch is not lost between polls. Do not add system-I2C touch
reads while the radio is active.
Ping programs its 300 ms completion budget into the chip TX timer. Managed
RX rejects CRC/header failures before FIFO reads, acknowledges observed IRQs,
and applies RTC cleanup after timed RX or early stop. Preserve fractional
metrics in `lora_metrics`; operation errors warn and trigger cleanup. Preserve
PA/OCP, channels, payload and runtime C153 detection; compile-time Lite prunes
both SX1262 crates.

## Firmware examples as tutorial code

Firmware under `firmware/` (`simple-debug-fw` and `embassy-debug-fw`)
must serve as educational reference code. Every function, method,
struct, enum, and constant (public or private) must have comprehensive
rustdoc explaining what it does, hardware nets/buses involved,
expectations, and error handling. Include abundant in-line comments
explaining hardware register sequencing, GPIO electrical configurations
(pull-ups, input modes), bus arbitration, Embassy task scheduling,
stack buffer usage, and reset/wake-up cycles. Ground descriptions
in authoritative terminology from *The Embedded Rust Book*,
*The Rust on ESP Book*, and *The Embassy Book*.

## Named constants and datasheets

Do not put magic numbers or bytes in firmware. Use grouped
`enum` / `const` values with logical names. Every definition
comments **what it means** and **where it came from**.
Markdown (including rustdoc) prefers those titles, not the
raw encoding. Prefer the board crate over a second copy of a
GPIO number.

The hardware skill may print hex and GPIO numbers in mapping
tables. Keep the map next to the name: meaning, and source.

Cite a datasheet by catalog **Id**, **section number** (when
the sheet has one), and **section title**. Do not cite page
numbers (they drift across translations and M5 copies).
Catalog:
[datasheets.md](../.agents/skills/m5stack-papermono-hardware/resources/datasheets.md).

Board nets: living HTML **PinMap** on the product pages
([catalog.md](../.agents/skills/m5stack-papermono-hardware/references/catalog.md)),
absorbed in
[pin-map.md](../.agents/skills/m5stack-papermono-hardware/references/pin-map.md).
Rust encoding: `crates/m5stack-papermono-lite` and
`crates/m5stack-papermono`.

## EPD refresh modes

Call site is `m5stack-papermono-lite::display::OtpRefresh`.
No MCU LUT. Do not stamp `RefreshMode` / `epd_*`. What to
do:
[display.md](../.agents/skills/m5stack-papermono-hardware/references/display.md).
What not to do:
[safety.md](../.agents/skills/m5stack-papermono-hardware/references/safety.md).

| `OtpRefresh` | CDC title | `0x22` |
| --- | --- | --- |
| `GrayFull` | `otp_gray` | `0xD7` |
| `MonoFull` | `otp_mono` | `0xF8` then `0x14` |
| `Partial` | `otp_partial` | `0xFF` |

`GrayFull` invalidates the mono baseline. `Partial` needs
that baseline. After gray, `MonoFull` before any `Partial`.
**Lite (2026-09-01) failure, abandoned:** skip left Ferris
until overdrawn; the `Partial` was fast. Successes and
failures: hardware skill
[display.md](../.agents/skills/m5stack-papermono-hardware/references/display.md#refresh-trials-lite-2026-09-01).
After shared `PARTIALS_BEFORE_FULL` (10) partials, the next monochrome
update uses `MonoFull`, including same-card redraws. Use the shared
`display::mono_full_due` helper; it also requires a full refresh when
the mono baseline is missing. Physical ghosting confirmation remains
open for both SKUs. Do not send a second bare Mode 1.

`RefreshMode` is the official HTML **M5GFX LUT Refresh
Speed** catalog only (PaperMono lab, reference only). Not a
timeout and not a `0x22` map.

embassy-debug: tones use `GrayFull`. Splash / shapes /
legend / bluetooth / wifi_survey / wifi_ap use
`paint_mono_fast` (`MonoFull` then `Partial` within the budget).
Same-card status redraws, orientation remaps, navigation and sleep
notices all honor the ten-partial budget; there is no `soft` argument.
Embassy-debug Prev/Next arm after both buttons release
(release edges) so a hold through Shapes paint does not require
a second press. Target enter uses `enter_mono` (`MonoFull`). Marks use
`Partial`, preceded by a full white clear when the baseline or budget
requires it. Deep sleep after each refresh; hardware reset to
wake. No `otp_fast` stamp. Refresh contract:
[display.md](../.agents/skills/m5stack-papermono-hardware/references/display.md).
