# Rust software paths

This skill is the board contract, not a host toolchain.
Consuming projects supply their own flash and UART tools. Two
stacks are valid on this MCU:

| Stack | When |
| --- | --- |
| `no_std`: `esp-hal` + `esp-rtos` / Embassy | Bare-metal async |
| `std`: `esp-idf-hal` + `esp-idf-svc` | Share ESP-IDF drivers/partition story with vendor C++ firmware |

Encode [pin-map.md](pin-map.md) in the two board crates:
`m5stack-papermono-lite` (`C153-Lite`, shared map and `BoardModel` runtime
profile) and `m5stack-papermono` (`C153`, NFC + LoRa). That split is two
crates, not a Cargo feature
([crates/AGENTS.md](../../../../crates/AGENTS.md)). Unified firmware
images auto-detect board identity via boot-time ST25R3916 NFC probe at I2C
address `0x50`; on Lite, radio GPIOs stay undriven and floating, and UI
cards are dynamically skipped. Pruned Lite-only builds compile with
`--no-default-features --features lite`. Chip drivers stay
MCU-agnostic. Register facts come from
[datasheets.md](../resources/datasheets.md). USB/flash geometry:
[flashing.md](flashing.md). Observed silicon:
[measure.md](measure.md) (both SKUs USB/flash and C153 radio results). Official HTML
`epd_*` times are PaperMono lab reference
([display.md](display.md)).

Named `enum` / `const` values, not magic bytes. Comments cite
catalog id plus datasheet section number and title. Markdown
prefers those titles. Firmware call site is `OtpRefresh`
(`otp_gray` / `otp_mono` / `otp_partial`). `RefreshMode`
is the official HTML **M5GFX LUT Refresh Speed** catalog
only ([display.md](display.md)). Firmware packages also
read
[firmware/AGENTS.md](../../../../firmware/AGENTS.md).

Do not mix this page with PlatformIO / `idf.py`. Those trees are
wiring evidence in [cpp-platformio.md](cpp-platformio.md). Do not
treat `esp-hal` as the only legal Rust stack. Never a generic
SSD1677 four-gray LUT. Never GPIO45/46 power latching. Never `bq27xxx`.

## Repository dependency stack

The consuming repository records published releases and approved crypto
pins in [dependencies.md](../../../../docs/dependencies.md). Board/chip
crates retain Rust 1.88. Host tools need 1.95 and both examples require
Xtensa Rust 1.100. The radio feature registers software AES-128 ECB/CMAC,
P-256 ECDH and one ChaCha12 RNG. Boot seeds it through an enabled HAL
TRNG and releases the temporary ADC entropy source before wireless startup.
These are software contracts, not fresh silicon measurements.

## On-unit Wi-Fi and BLE (Lite measured; C153 scan open)

Official HTML names 2.4 GHz Wi-Fi. Silicon also exposes BLE.
Listen-only `wifi n=` / `ble n=`, BLE passkey pairing as
`PaperMono`, and WPA2 SoftAP (`PaperMono-AP` / `mono2026`,
gateway `192.168.4.1`, DHCP, JSON HTTP on port 80) are
recorded for `C153-Lite` in [measure.md](measure.md). Survey
and SoftAP are mutually exclusive in the consuming firmware.
WPA3/SAE is not available in the precompiled `esp-radio`
ESP32-S3 blob. No NVS writes for radio bring-up. Close
[nyc-wifi-ble](../resources/not-yet-confirmed.md#nyc-wifi-ble)
per SKU; C153 NFC and LoRa are confirmed live, while other peripherals remain item-specific.

Board crates live under `crates/` (host-testable, no `esp-hal`).
`simple-debug-fw` is a workspace member, not a default-member.
Nearest rules:
[firmware/AGENTS.md](../../../../firmware/AGENTS.md),
[crates/AGENTS.md](../../../../crates/AGENTS.md).
