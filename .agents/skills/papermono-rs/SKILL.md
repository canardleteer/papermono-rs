---
name: papermono-rs
description: >-
  Use when working in the papermono-rs repository: cargo xtask, ci,
  detect-connected, monitor, backup / confirm / restore, flash-app,
  build-fw, the USB session lock, clap / espflash host CLI rules, board
  crates (`m5stack-papermono-lite`, `m5stack-papermono`), or this
  repository's Rust path on the M5Stack PaperMono or PaperMono-Lite.
  Board pins, rails, and datasheets live in the sibling
  m5stack-papermono-hardware skill — read that first for wiring.
---

# papermono-rs

Host tools and Rust software path for **this repository**. Board
wiring, enclosure, and datasheets are
[`m5stack-papermono-hardware`](../m5stack-papermono-hardware/SKILL.md).
Read that skill first for pins and rails. Do not mix a stack’s APIs
into the pin map.

The selected dependency stack and reproducible host checks live in
[dependencies.md](../../../docs/dependencies.md). Board/chip crates retain
Rust 1.88. Host tools require 1.95 and both firmware examples use Xtensa
Rust 1.100. The ESP family includes the approved radio release candidate.
TrouBLE and Embassy crypto use full commit pins. Dated live results below
describe earlier firmware.

Host releases and NFC decoding dependencies are listed in the dependency
guide. Snapshot tests check the SHA-256 and lock contracts. The asset
encoder's test compares the packed Ferris bitmaps and SVG checksum with
the committed assets.

GitHub Actions runs the same locked `xtask ci` gate with host Rust 1.100.1
and Xtensa Rust 1.100.0.0. Dependabot groups updates weekly for Cargo and
GitHub Actions. See [the workflow](../../../.github/workflows/ci.yml) and
[verification commands](../../../docs/dependencies.md#reproduce-host-verification).

This repository is **host-verified by default**. Landing xtask source
is not permission to open a port. Do not open USB-Serial/JTAG unless
the human **explicitly asked to run** a live command on a device in
that message. The always-on copy of that gate is the root
`AGENTS.md`.

## How to read this skill

1. **xtask** — [references/xtask.md](references/xtask.md). Command
   catalog, **tool verification ledger**, USB session lock,
   `ESPFLASH_PORT`, no Cargo runner. Snapshot how-to:
   [firmware-snapshot-management.md](../../../docs/firmware-snapshot-management.md).
2. **Rust** — [references/rust.md](references/rust.md). Chip
   crates, `docs/API-RULES.md`, `docs/CRATES.md`, Xtensa
   `build-fw`.
3. **Layout** — [references/layout.md](references/layout.md).
   Workspace paths, clap/espflash/MSRV, lockfile. Splash
   Ferris (SVG + 1bpp) lives under
   `firmware/embassy-debug/assets/`
   ([SOURCE.md](../../../firmware/embassy-debug/assets/SOURCE.md)).
   Human how-to:
   [getting-started.md](../../../docs/getting-started.md),
   firmware package READMEs, root firmware-examples.
4. **Hardware** —
   [`m5stack-papermono-hardware`](../m5stack-papermono-hardware/SKILL.md).
   Pins, rails, datasheets, SKU differences.

## Do not connect unless asked

Discovery and flash I/O go through `cargo xtask`, not bare
`espflash`, `esptool`, `idf.py flash`, or PlatformIO upload. Do not
run those tools, `probe-rs`, or `cargo xtask` against hardware unless
the human asked to run that live command:

- Live: `detect-connected --probe`, live `backup-factory-firmware`,
  `confirm-factory-firmware`, `restore-factory-firmware`,
  `flash-app`, `monitor`
- Host-only (no USB): `detect-connected` without `--probe`,
  `backup-factory-firmware --import`, `vet-idle-log`,
  `build-fw`, `ci`

When a live ask is present, the **only** in-repo device I/O is
`cargo xtask` as catalogued in [xtask.md](references/xtask.md).
`monitor` needs the usbfs udev rule
([xtask.md](references/xtask.md#usbfs-udev-for-monitor)).

`flash-app --force` is an explicit identity override for a copied
original. It still requires every local original to agree on the
`factory` offset and size, match the measured live flash size, and
cannot be combined with `--capture`.
The write remains limited to the validated `factory` partition; image
format and size checks and `--yes` remain required.

When they accept `flash-app`, pack every **safe unattended**
probe into that image (I2C roster, `FLAG`, `CHIP_ID`, lamp +
`EPD_VDD`, leftover input levels). Do not split those across
downloads. Host-only captures that need no button run in the
same session. Packed listen-only radio (`wifi n=` / `ble n=`,
no MAC/BSSID/IRK, no NVS write) stays ask-first; then those
counts ride that listen. The landing `embassy-debug` image
already defaults `--features radio` for BLE pairing + Wi-Fi
survey / SoftAP cards (idle until touch). Sleep
(`wake src=` / `sleep rtc=`) is the same ask-first rule for
packed probes. The always-on copy is root `AGENTS.md`
(**Pack one flash**).

Implemented is not proven. Read the
[tool verification ledger](references/xtask.md#tool-verification-ledger)
before assuming a command works on silicon.

**Both SKUs have live factory evidence:** `detect-connected` (run
and download) and C153 factory backup/partition results are recorded in the
hardware measurement ledger. Host-tool live verification is mainly Lite:
`detect-connected` (run and download), `--probe` (`NoReset`), named backup /
confirm / restore, and `flash-app` (`factory` at `0x10000`; short-press red
after). `monitor` has also been live-tested on C153 with the current custom
image; stock is silent and custom images print `simple-debug:`. Silicon facts:
hardware
[measure.md](../m5stack-papermono-hardware/references/measure.md).
C153 USB and partition-table results are recorded in the
hardware ledger; JEDEC bytes and PSRAM remain unmeasured.
Official HTML `epd_*` times are PaperMono lab
reference only
([display.md](../m5stack-papermono-hardware/references/display.md)).

A device may be attached for unrelated reasons; ignore it.

## Ferris splash art

In-repo under
[`firmware/embassy-debug/assets/`](../../../firmware/embassy-debug/assets/).
Catalog and encode:
[SOURCE.md](../../../firmware/embassy-debug/assets/SOURCE.md).

- **Original Ferris:** Karen Rustad Tölva,
  [rustacean.net](https://rustacean.net/)
  (`rustacean-flat-happy`). rustacean.net waives copyright
  and neighboring rights (CC0-style dedication).
- **Line-art monification:** in-repo line art
  (`ferris-happy-line-art.svg`).
- Firmware include is `ferris.1bpp` (360×240). Invert pair
  is stored beside it, not linked into the image.

## Crate map

| Path | Role |
| --- | --- |
| `crates/papermono-log/` | Host-tested USB-Serial/JTAG lines for both images |
| `crates/ssd1677-otp/` | Panel OTP sequences. No MCU LUT |
| `crates/m5pm1/` | PMIC registers + PWM0 |
| `crates/m5ioe1/` | Expander banks + IP2315 gate typestate |
| `crates/m5stack-papermono-lite/` | Board crate. `C153-Lite` + shared pin map |
| `crates/m5stack-papermono/` | Board crate. `C153`; re-exports Lite; NFC + LoRa |
| `host/papermono-host/` | Host library. Live methods take the USB lock |
| `host/papermono-host/udev/` | usbfs udev rule for `monitor` |
| `xtask/` | Clap front-end (`cargo xtask`, `publish = false`) |
| `developer-data/` | Gitignored. Sealed snapshots under `backups/`; confirm JSON under `confirm-records/` |
| `firmware/simple-debug/` | Workspace member, not a default-member. Blocking `esp-hal` Lite heartbeat |
| `firmware/embassy-debug/` | Workspace member, not a default-member. Embassy cards + lamp |

Crate verdicts before adoption:
[docs/CRATES.md](../../../docs/CRATES.md).

Never commit a MAC, serial number, USB serial string, NVS blob,
flash image, dump SHA, or unit-id. `developer-data/` is
gitignored on purpose. Never add a Cargo `runner`. Never
`erase-flash`. Never `espflash flash`. Do not assume arbitrary
partition offsets or 32 MB geometry.
Do not init NFC or LoRa on PaperMono-Lite. Official eval
firmware is
[M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo)
(one ELF; runtime NFC probe). Sequences live in the hardware
skill
[user-demo.md](../m5stack-papermono-hardware/references/user-demo.md).
Do not `idf.py flash` it from this repo.

## SX1262 sessions

The generic `sx1262-phy` pins both `lora-phy` and `lora-modulation` at the
revision documented in the dependency guide. Default and LoRaWAN features
are disabled. Registry publication requires a separate package review.
Upstream validates and programs modulation with the Semtech LDRO table
and masked TX bandwidth workaround. Preserve catalog `sx1262` Rev 2.2
§13.4.5.2 “LoRa Modulation Parameters” and §15.1.2 “Workaround” citations.
Every chip-I/O method awaits async `SpiDevice` and cooperative BUSY polling.
Firmware composes NSS with `ExclusiveDevice`, awaits sequences to completion,
and restores NSS before shutdown/startup recovery after cancellation.
Typed/raw TX require a nonzero hardware timeout; ping uses 300 ms.
Managed RX rejects corrupt frames before FIFO access, acknowledges observed
IRQ bits, handles wrapping offsets and cleans up timed-RX RTC state.
`lora_metrics` carries fractional readings without changing existing lines. BSP
re-exports preserve imports; PaperMono pins/presets and `RadioHooks` stay in
`m5stack-papermono::lora`.
Borrow system I2C only for control and verification operations. Keep
synchronization in firmware. Startup and shutdown always confirm antenna
mode, drive, latch and sampled level; initial pre-TX cadence is one.
Startup uses the current PaperMono LoRa tutorial's rail-first 200 ms
wait, 100 ms reset assertion and 200 ms after release, then BUSY readiness.
Host mocks check the timing. One normal async RX session on C153 was live-tested
2026-10-02, confirming startup/shutdown readbacks and one controlled packet;
the delay values, failure recovery, sustained sessions and actual TX power
remain open in the hardware measurement ledger.
Twenty or forty needs deliberate configuration and C153 evidence.
Failures warn on serial, block TX and run cleanup. Session summaries
report verification counts. Both short and sustained sessions keep
antenna control high between packet, standby and channel operations.
C153-Lite outputs stay undriven and pruned builds exclude `sx1262-phy`
and `lora-phy`. Host verification cannot confirm RF behavior; the single C153
receive result does not measure radiated TX power.

Firmware remembers failed or interrupted cleanup across short diagnostic
wrappers. A later operation must confirm shutdown before starting again.
