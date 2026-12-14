# `papermono-rs`

> [!IMPORTANT]
> This repository is not currently stable, and is being built as we
> confirm hardware capabilities and code.

Embedded Rust tooling and crates for the
[M5Stack PaperMono](https://docs.m5stack.com/en/core/PaperMono) and
[PaperMono-Lite](https://docs.m5stack.com/en/core/PaperMono-Lite).

The board contract and a safety-first host CLI (`cargo xtask`)
are here. Board crates:
`m5stack-papermono-lite` (`C153-Lite`, shared map) and
`m5stack-papermono` (`C153`, NFC + LoRa).
The generic [`sx1262-phy`](crates/sx1262-phy) wraps pinned `lora-phy` with
awaited chip I/O and explicit lifecycle and TX-readiness hooks.
`simple-debug-fw` and `embassy-debug-fw` are workspace members,
not default-members.
The [CI workflow](.github/workflows/ci.yml) runs the host and Xtensa gate on
every pull request and push to `main`. See
[Dependencies and validation](docs/dependencies.md) for local checks.

- Host tools are: `cargo xtask` over `host/papermono-host`.
- **Read [docs/SAFETY.md](docs/SAFETY.md) before flashing or
  probing a unit.** A mistake can damage the panel (DC imbalance
  / invented LUTs), hang the system I2C bus (IP2315), or lose
  per-unit PHY calibration.
- **[Getting started](docs/getting-started.md)** (host verify, Xtensa,
  firmware install & run).
- [Snapshot HOWTO](docs/firmware-snapshot-management.md).
  Snapshot that unit before the first custom image if you care
  about PHY cal.
- [Hardware details](.agents/skills/m5stack-papermono-hardware/SKILL.md).
  Pin map, rails, SKU differences, datasheet cache.
- Open measurements:
  [not-yet-confirmed.md](docs/not-yet-confirmed.md)
  (`nyc-*`). Name PaperMono (`C153`) vs PaperMono-Lite
  (`C153-Lite`).
- Crate verdicts: [docs/CRATES.md](docs/CRATES.md).
- Other docs live in [`docs/`](./docs).
  `docs/SAFETY.md`, `docs/DATASHEETS.md`, and
  `docs/not-yet-confirmed.md` are symlinks into the hardware
  skill.

## Hardware Verification

Hardware observations are scoped to the tested SKU and conditions.
See [measured hardware](.agents/skills/m5stack-papermono-hardware/references/measure.md)
and [open measurements](docs/not-yet-confirmed.md).

### PaperMono + PaperMono-Lite Setup

The default firmware detects board hardware at startup and operates PaperMono
(`C153`) and PaperMono-Lite (`C153-Lite`):

1. **Unified Default Binary**: The default firmware image includes full
   peripherals and dynamic board profile detection (`BoardModel`). At boot,
   the firmware probes ST25R3916 NFC IC identity at I2C address `0x50`
   (matching the official `M5PaperMono-UserDemo` `Hal::detectBoardVariant`
   hardware discriminator):
   - When detected (`C153`), the system initializes LoRa SPI and the full
     11-card UI carousel (`Splash`, `MeshCoreListen`, `MeshCoreTest`, `Nfc`,
     `WifiAp`,
     `WifiSurvey`, `Bluetooth`, `Legend`, `Shapes`, `Tones`, `Targets`).
   - When unpopulated or NAK (`C153-Lite`), the board model is set to
     `PaperMonoLite`. All radio initialization is safely bypassed, leaving
     unpopulated radio GPIOs completely quiescent and floating. The UI
     carousel automatically skips NFC and LoRa cards, presenting an 8-card
     flow without unpopulated features.
2. **Hardware Safety**:
   - Radio test pads and unpopulated nets on `C153-Lite` stay undriven,
     avoiding back-powering unpopulated silicon or driving floating pins.
   - The ST25R3916 NFC field is energized only during deliberate
     user-initiated polling and is powered down immediately when idle.
   - The SX1262 LoRa module operates with internal LDO regulation, hardware
     over-current protection (OCP 60 mA), the retained +14 power command, and
     an active antenna switch (`PYG2`) engaged only when the transceiver is
     powered. Startup, shutdown and every packet TX confirm antenna
     output mode, push-pull drive, latch and sampled level. Failed checks
     block TX and show a radio error. MeshCore Listen is passive. MeshCore
     Test sends one signed announcement and opens a 60-second TRACE window.
     Each transmit timeout is calculated from the packet's airtime.
3. **Compile-Time Pruning**: For users desiring minimal binary footprint or
   Lite-only builds, passing
   `--no-default-features --features lite` completely compiles out all
   `C153` radio driver crates and dependencies at compile time, reducing
   flash consumption. See [firmware build commands](docs/dependencies.md#package-firmware-variants).

## Firmware Examples

<div align="center">
  <img src="docs/assets/first-ferris.png"
       alt="embassy-debug splash on PaperMono-Lite, USB-C down"
       height="360">
  <img src="docs/assets/koch-snowflake.png"
       alt="embassy-debug 3-degree Koch snowflake card on PaperMono-Lite"
       height="360">
  <img src="docs/assets/battery.png"
       alt="embassy-debug Legend card with battery gauge on PaperMono-Lite"
       height="360">
  <img src="docs/assets/pm-wifi.png"
       alt="embassy-debug Wi-Fi Hotspot and Server card on PaperMono-Lite"
       height="360">
</div>

- [plain](./firmware/simple-debug)
  - [quick install](./docs/getting-started.md#path-a--without-embassy-simple-debug)
- [embassy-rs](./firmware/embassy-debug)
  - [quick install](./docs/getting-started.md#path-b--with-embassy-embassy-debug)
  - [MeshCore Listen and Test](docs/getting-started.md#check-meshcore-on-papermono)
  - [optional sleep and Wi-Fi builds](./docs/dependencies.md#optional-embassy-build-settings)

The Embassy image uses panel OTP waveforms. After ten partial updates, the
next monochrome redraw performs a full clearing refresh, including updates
on the same card.

## cargo xtask

From the repo root (`cargo xtask <subcommand>`).
`cargo xtask --help` lists flags.

Live commands take `--port` or `ESPFLASH_PORT`; if unset they
need exactly one Espressif USB-Serial/JTAG (`303a:1001`).
QinHeng `1a86:55d3` is refused. Hold the red power button for about
two seconds to enter download mode manually. `flash-app --usb-reset`
can enter download mode through the native USB connection.

| Command | USB? | Summary |
| --- | --- | --- |
| `detect-connected` | no, unless `--probe` | List `303a:1001` nodes. `--probe` opens the flasher |
| `backup-factory-firmware` | live dump yes; `--import` no | Named capture or `--as-original` under `developer-data/backups/`. Alias `backup-firmware` |
| `confirm-factory-firmware` | yes | Compare live flash to that unit's original, or `--capture SLUG` |
| `restore-factory-firmware` | yes | write-bin that unit's original or `--capture` (`--yes`). Never a full-chip erase |
| `flash-app` | yes | Write and verify `--image FILE` in snapshot `factory`. Needs `--yes`. `--usb-reset` enters download mode over native USB. `--boot` attempts a watchdog restart after verification. `--force` checks live flash size and factory geometry for copied originals |
| `vet-idle-log` | no | Host-only idle grammar on a `monitor` capture |
| `build-fw` | no | Build `simple-debug` or `embassy-debug`, package the application, and check it against the 15 MiB stock factory partition |
| `ci` | no | Run the host and Xtensa checks. Add `--release-firmware` to build and validate the default and `lite` variants of both images |
| `monitor` | yes | USB-Serial/JTAG listen at 115200 (usbfs). Short-press red if the board stays in download mode after `flash-app` |
| `meshcore-check` | yes | C153 passive receive. Add `--active` to send an advert and up to three Direct Pings to verified peers |

## SKUs

| SKU | Product | Difference |
| --- | --- | --- |
| `C153` | PaperMono | ST25R3916 NFC + Stamp LoRa-1262; gray case |
| `C153-Lite` | PaperMono-Lite | No NFC, no LoRa; white case |

Shared: ESP32-S3R8, 16 MB flash, 8 MB octal PSRAM, 3.97" 480×800
SSD1677 4-gray, FT6336G, frontlight, M5PM1, M5IOE1, 1150 mAh.

## License

Sources in this repository are licensed under the MIT license. See
[LICENSE](LICENSE).

Product and company names referenced herein belong to their respective
trademark holders. This project maintains no official affiliation with
M5Stack or Espressif.
