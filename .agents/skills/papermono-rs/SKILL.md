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

See [dependencies and validation](../../../docs/dependencies.md) for the
software ecosystem by feature and host-only checks. The
[CI and maintainer review](references/xtask.md#github-actions)
section records when release packaging runs and what settings to review.

This repository is **host-verified by default**. Landing xtask source
is not permission to open a port. Do not open USB-Serial/JTAG unless
the human **explicitly asked to run** a live command on a device in
that message. The always-on copy of that gate is the root
`AGENTS.md`.

## How to read this skill

1. **xtask** — [references/xtask.md](references/xtask.md). Command
   catalog, USB session lock,
   `ESPFLASH_PORT`, no Cargo runner. Snapshot how-to:
   [firmware-snapshot-management.md](../../../docs/firmware-snapshot-management.md).
2. **Rust** — [references/rust.md](references/rust.md). Chip
   crates, `docs/API-RULES.md`, `docs/CRATES.md`, Xtensa
   `build-fw`, Embassy sleep options and Wi-Fi flash placement.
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
Use `flash-app --usb-reset` to request download mode on native
Espressif USB-Serial/JTAG. `flash-app --boot` requests a guarded restart
after the factory write verifies. Check CDC for the new app. If it remains
in download mode, short-press red once.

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

The [unattended C153 bench](../../../firmware/embassy-debug/README.md#c153-unattended-bench)
requires `bench`, `PAPERMONO_BENCH=1` at build time, and detected `C153`.
It reports OTP paints and RTC wake timing, a passive MeshCore listen,
GPIO4 cleanup, a passive Wi-Fi survey, and a bounded SoftAP and BLE pairing
window. Its measurements replay on CDC after USB reconnects within the boot.
The [C153 bench observations](../m5stack-papermono-hardware/references/measure.md#c153-embassy-bench)
record the guarded boot, RTC timing, and Wi-Fi and BLE coexistence.

The [Bluetooth card](../../../firmware/embassy-debug/README.md#step-4-change-cards)
offers **Disconnect** on a live link. It reports **Ready to pair** after
the controller resumes advertising. On a saved-bond reconnect in the
same boot, check `pair state=bond_encrypted` and read the encrypted token.

Use the [hardware observations](../m5stack-papermono-hardware/references/measure.md)
for SKU-specific evidence.

A device may be attached for unrelated reasons; ignore it.

## MeshCore diagnostics

On C153, the boot probe enters RC standby before reading chip status,
retries one transient error after verified shutdown, and replays
`lora_boot` over CDC. MeshCore Listen receives without transmitting.
MeshCore Test sends one signed zero-hop advert and handles directed
single-target TRACE only during its 60-second window.

`cargo xtask meshcore-check` takes the USB session lock and drives the
same sessions. Explicit `--active` follows passive reception with the
test advert and one Direct Ping per verified, recent peer, up to three.
Stop, navigation, sleep, expiry and faults all lead to verified park.
Embassy captures Bluetooth and Wi-Fi card contents before BUSY. The
Bluetooth card defers progress for 500 ms after Disconnect.
[Operator instructions](../../../firmware/embassy-debug/README.md#step-4-change-cards).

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
| `crates/st25r3916/` | ST25R3916 NFC controller driver |
| `crates/sx1262-phy/` | Async SX1262 chip operations and lifecycle |
| `crates/m5stack-papermono-lite/` | Shared pin map, OTP refresh policy, and runtime SKU type |
| `crates/m5stack-papermono/` | Board crate. `C153`; re-exports Lite; NFC + LoRa |
| `host/papermono-host/` | Host library. Live methods take the USB lock |
| `host/papermono-host/udev/` | usbfs udev rule for `monitor` |
| `xtask/` | Clap front-end (`cargo xtask`, `publish = false`) |
| `developer-data/` | Gitignored. Sealed snapshots under `backups/`; confirm JSON under `confirm-records/` |
| `firmware/simple-debug/` | Xtensa workspace member. Blocking `esp-hal` USB-Serial/JTAG heartbeat |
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
same revision in its [Cargo manifest](../../../crates/sx1262-phy/Cargo.toml).
Default and LoRaWAN features are disabled. Registry publication requires a
separate package review.
Upstream validates and programs modulation with the Semtech LDRO table
and masked TX bandwidth workaround. Preserve catalog `sx1262` Rev 2.2
§13.4.5.2 “LoRa Modulation Parameters” and §15.1.2 “Workaround” citations.
Every chip-I/O method awaits async `SpiDevice` and cooperative BUSY polling.
Firmware composes NSS with `ExclusiveDevice`, awaits sequences to completion,
and restores NSS before shutdown/startup recovery after cancellation.
Typed and raw TX require a nonzero hardware timeout. The MeshCore cards
derive it from the packet airtime.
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
Host mocks check the timing. For board evidence and its limits, see
[C153 LoRa observations](../m5stack-papermono-hardware/references/measure.md#lora).
Twenty or forty needs deliberate configuration and C153 evidence.
Failures warn on serial, block TX and run cleanup. Session summaries
report verification counts. Both short and sustained sessions keep
antenna control high between packet, standby and channel operations.
C153-Lite outputs stay undriven and pruned builds exclude `sx1262-phy`
and `lora-phy`. Actual RF output requires physical measurement.

Firmware remembers failed or interrupted cleanup across short diagnostic
wrappers. A later operation must confirm shutdown before starting again.
