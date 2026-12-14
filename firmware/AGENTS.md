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
| `embassy-debug/` | `esp-hal` + Embassy | Unified `C153` + `C153-Lite` auto-detecting, pruned Lite via `--no-default-features --features lite` | Member. `image=embassy-debug`. Default `c153` + `touch` + `panel` + `sleep` + `radio` + `orient`. `mic` and `bench` opt in. Auto-detects C153 and C153-Lite at boot via ST25R3916 I2C probe and filters UI cards. |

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

Build both examples with the Xtensa compiler selected by the
[CI workflow](../.github/workflows/ci.yml). The package manifests declare
the compatible ESP stack and crypto dependencies.

`radio` alone enables the software AES-128 ECB, AES-128 CMAC and P-256
ECDH drivers and one ChaCha12 RNG registration. Seed before BLE startup
from HAL `Trng` with `TrngSource`, then drop the TRNG and its temporary
ADC entropy source before starting wireless hardware. Unseeded crypto RNG
access must panic explicitly. Keep bonds in RAM and preserve CDC/GATT/UI
behavior. The shared glue is tested by `xtask/tests/radio_crypto.rs`.
Keep the BLE link state and card revision coherent so a touch on an old
frame cannot close a new connection. Host checks live in
`xtask/tests/embassy_ble_pairing.rs`.
Request SMP pairing for a peer without a stored bond. For a known bond,
serve GATT while the central starts link encryption with its saved key.
Embassy Debug offers CPU power-down and BLE modem sleep as independent
opt-ins. Use the [Embassy build settings](../docs/dependencies.md#optional-embassy-build-settings)
for host-only builds and check both SKU layouts when changing internal RAM.

Apply the shared Wi-Fi ceiling of 16.5 dBm after the controller starts and
after each station or SoftAP mode change. Confirm the driver accepted the
limit before marking the hotspot active. The hardware skill records the
[RF source and verification scope](../.agents/skills/m5stack-papermono-hardware/references/sources.md#wi-fi-transmit-power).

## LoRa sessions

C153 uses `sx1262-phy` via BSP re-exports and `RadioHooks`. Borrow system
I2C for startup, shutdown and TX checks. Use the shared MeshCore preset
for both cards. Startup follows the PaperMono rail-first reset timing
and enters RC standby before sampling chip status. Retry one transient
failure after verified shutdown. Replay the final state as `lora_boot`.
A persistent boot fault disables the MeshCore actions.

Keep PYG2 high throughout each session. Recheck the digital antenna
controls on every TX. The hardware timer is calculated from frame
airtime. Await complete async SPI3 sequences before acting on Stop.
The UI latches a GPIO4 falling edge while it owns the radio window.
After Stop, navigation, sleep, expiry or fault, await verified shutdown.
MeshCore Listen sends zero RF frames. MeshCore Test announces once and
answers only a directed TRACE to the boot-local identity during the
window. The USB request uses these same sessions.
[LoRa observations](../.agents/skills/m5stack-papermono-hardware/references/measure.md#lora).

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

`display::panel::OtpPanel` requires a BUSY rise and fall after each
Master Activation, including both stages of `MonoFull`. On a timeout or
transport error, the firmware reports `panel_error` on CDC and keeps
physical navigation available. Recovery observes idle before resetting
and reestablishes the monochrome baseline before any partial update.
What not to do:
[safety.md](../.agents/skills/m5stack-papermono-hardware/references/safety.md).

| `OtpRefresh` | CDC title | `0x22` |
| --- | --- | --- |
| `GrayFull` | `otp_gray` | `0xD7` |
| `MonoFull` | `otp_mono` | `0xF8` then `0x14` |
| `Partial` | `otp_partial` | `0xFF` |

`GrayFull` invalidates the mono baseline. `Partial` needs
that baseline. After gray, `MonoFull` before any `Partial`.
After shared `PARTIALS_BEFORE_FULL` (10) partials, the next monochrome
update uses `MonoFull`, including same-card redraws. Use the shared
`display::mono_full_due` helper; it also requires a full refresh when
the mono baseline is missing. Physical ghosting confirmation remains
open for both SKUs. Do not send a second bare Mode 1.

`RefreshMode` is the official HTML **M5GFX LUT Refresh
Speed** catalog only (PaperMono lab, reference only). Not a
timeout and not a `0x22` map.

Embassy captures the visible card and orientation before composing the
planes. Cache only the view that completes BUSY. Invalidate it on failed
writes, sleep or out-of-band paints. Bluetooth keeps the old frame for
up to 500 ms after a Disconnect request while advertising resumes.
Tones use `GrayFull`. Splash / shapes /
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
