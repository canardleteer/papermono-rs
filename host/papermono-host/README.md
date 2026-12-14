# papermono-host

Programmatic host API for M5Stack PaperMono and PaperMono-Lite USB
detect, factory backup / confirm / restore, and CDC monitor
(modem lines off; `--reset` does not recapture on Lite).

The [package manifest](Cargo.toml) declares the minimum Rust version.
Snapshot identities and USB session lock names use lowercase SHA-256 hex.

`cargo xtask` is the clap front-end. Callers pass a `Layout`
(developer-data / backups root), not a hardcoded repo path.

Host-only UART grammar: `vet_idle_log` plus `papermono-log`
parse (no USB). Splits glued `simple-debug:` records. There
is no `learn-uart` CLI.

This crate does not flash unless a caller invokes restore or
`flash-app` with `--yes` and a matching per-unit snapshot. Never
`espflash flash`. Never a full-chip erase. `flash-app` writes the
snapshot `factory` partition only. `flash-app --usb-reset` enters download
mode through the native Espressif USB controller. `flash-app --boot` requests a
guarded ESP32-S3 watchdog restart after the factory write verifies.

`monitor` needs usbfs write access to `303a:1001`. Copy
[udev/99-papermono-usb.rules](udev/99-papermono-usb.rules) to
`/etc/udev/rules.d/`, reload udev, and replug. Operator steps:
the papermono-rs skill
[xtask.md](https://github.com/canardleteer/papermono-rs/blob/main/.agents/skills/papermono-rs/references/xtask.md#usbfs-udev-for-monitor).

License: MIT

LoRa session logs include `lora_control` digital antenna evidence and
`lora_session` verification totals. The host classifies both record kinds;
unknown readback remains `unknown`, and failed checks carry `warning=1`.

The CDC parser also recognizes `lora_metrics` records with scaled integer
half-dBm RSSI and quarter-dB SNR. Existing `lora_rx` and `lora_scan` reports
retain their whole-unit formats.

`cargo xtask meshcore-check` uses the same exclusive USB lock as `monitor`.
It drives passive receive by default. `--active` follows the listen with
one advert and up to three Direct Pings to verified peers on C153.
