# Dependencies and validation

Package manifests declare direct dependencies and minimum Rust versions.
[`Cargo.lock`](../Cargo.lock) records the exact resolved versions and Git
revisions. Use `--locked` for validation. The
[CI workflow](../.github/workflows/ci.yml) selects the host compiler with
`RUSTUP_TOOLCHAIN` and the Xtensa compiler release with
`ESPUP_TOOLCHAIN_VERSION`.

## Dependencies by board feature

| Feature | Ecosystem |
| --- | --- |
| Shared peripheral drivers | `embedded-hal` and `embedded-hal-async` keep board and chip crates independent of the ESP HAL. |
| Firmware | `esp-hal` drives the ESP32-S3. The interactive image uses `esp-rtos` and Embassy for async tasks. |
| NFC (`C153`) | The in-tree `st25r3916` driver uses the CTAP and CBOR ecosystem to decode smart-card responses. |
| LoRa (`C153`) | `sx1262-phy` uses `lora-phy` and `lora-modulation`. The C153 board crate supplies power, reset, and antenna control. |
| BLE and Wi-Fi | The Embassy `radio` feature uses `esp-radio`. TrouBLE and Embassy crypto handle BLE pairing. Embassy networking and `edge-dhcp` serve the WPA2 hotspot. |
| Host USB and snapshots | `espflash` provides flash access, and `nusb` provides native USB CDC monitoring. |

See [crate roles and driver constraints](CRATES.md) and the
[firmware feature flags](../firmware/embassy-debug/Cargo.toml).

## RustSec audit

CI audits the lockfile against the RustSec advisory database. Use the audit
output and `cargo tree --workspace -i PACKAGE` to trace findings to their
consumers. The `unsafe-libyaml` advisory concerns the YAML parser used by
ESP configuration build scripts through `esp-config` and `serde_yaml`.
[RustSec advisory](https://rustsec.org/advisories/RUSTSEC-2024-0449).

## Reproduce host verification

Use the toolchains and checking tools selected in the
[CI workflow](../.github/workflows/ci.yml). The workflow runs on pull requests,
pushes to `main`, and manual dispatch. [Dependabot](../.github/dependabot.yml)
groups weekly updates by ecosystem.

```shell
. "$HOME/export-esp.sh"
cargo run --locked --package xtask -- ci
actionlint .github/workflows/ci.yml
```

The locked gate runs formatting, host Clippy and tests, the Xtensa feature
matrix, Markdown lint, dependency usage checks, and the RustSec audit.
GitHub Actions runs workflow lint with ShellCheck before installing the
toolchains. Pushes to `main` and manual runs also enable
`ci --release-firmware`.

For minimum-compiler checks, select the workspace board/chip minimum from
[`Cargo.toml`](../Cargo.toml) for the first command. Select the host
toolchain declared in [`xtask/Cargo.toml`](../xtask/Cargo.toml) and
[`papermono-host/Cargo.toml`](../host/papermono-host/Cargo.toml) for the second.

```shell
cargo check --locked -p papermono-log -p ssd1677-otp -p m5pm1 \
  -p m5ioe1 -p st25r3916 -p sx1262-phy \
  -p m5stack-papermono-lite -p m5stack-papermono
cargo test --locked -p papermono-host -p xtask
```

## Package firmware variants

Install the `espflash` release pinned in the
[CI workflow](../.github/workflows/ci.yml) for host-only image packaging. See the
[Xtensa setup](getting-started.md#the-firmware-xtensa) for toolchain
installation.

```shell
cargo run --locked --package xtask -- ci --release-firmware
```

This adds release builds of Simple Debug and Embassy Debug with default
features and the `lite`-only feature set. Each
`build-fw` call validates the ESP32-S3 image and reports the space it uses
and the bytes free in the measured 15 MiB `factory` partition. The ELF and
validated application are written under Cargo's target directory, which
honors `CARGO_TARGET_DIR`.

To build individual feature sets:

```shell
cargo xtask build-fw simple-debug
cargo xtask build-fw simple-debug --no-default-features --features lite
cargo xtask build-fw embassy-debug
cargo xtask build-fw embassy-debug --no-default-features --features lite
cargo xtask build-fw embassy-debug --all-features
cargo xtask build-fw embassy-debug --no-default-features \
  --features touch,panel,orient
```

Use the dependency tree to confirm that the radio-disabled build omits
TrouBLE, Embassy crypto, and `rand_chacha`.

```shell
cargo tree --locked -p embassy-debug-fw --target xtensa-esp32s3-none-elf \
  --no-default-features --features touch,panel,orient -e normal
```
