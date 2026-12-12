# Dependency stack

`Cargo.lock` records the resolved dependency versions. Use `--locked` when
reproducing verification. The releases in this guide were checked on
2026-12-11.

## Compilers

| Packages | Declared Rust minimum |
| --- | --- |
| Board/chip crates in `crates/` | 1.88 |
| `papermono-host`, `xtask` | 1.95 |
| `simple-debug-fw`, `embassy-debug-fw` | 1.100, from the Espressif Xtensa release |

Firmware targets `xtensa-esp32s3-none-elf`. Check `rustc +esp --version`
for [Espressif release 1.100.0.0](https://github.com/esp-rs/rust-build/releases/tag/v1.100.0.0).
Setup is in
[getting-started.md](getting-started.md).

## Selected releases and exceptions

| Component | Selection |
| --- | --- |
| ESP HAL / runtime | [`esp-hal` 1.3.0](https://github.com/esp-rs/esp-hal/releases/tag/esp-hal-v1.3.0), `esp-rtos` 0.5.0 |
| ESP support | `esp-println` 0.19.0, `esp-backtrace` 0.21.0, `esp-bootloader-esp-idf` 0.7.0, `esp-alloc` 0.12.0 |
| ESP radio | [`esp-radio` 1.0.0-rc.0](https://github.com/esp-rs/esp-hal/releases/tag/esp-radio-v1.0.0-rc.0), the approved release candidate |
| Embassy | Executor 0.10.0, sync 0.9.0, time 0.5.2, net 0.9.1, futures 0.1.2 |
| SoftAP networking | `edge-dhcp` 0.8.1, `edge-nal` 0.7.0, `edge-nal-embassy` 0.9.1 |
| BLE host and macros | TrouBLE commit [`b3d1a3bc95f2f7beb00e18cd9cd480b8e6587f77`](https://github.com/embassy-rs/trouble/tree/b3d1a3bc95f2f7beb00e18cd9cd480b8e6587f77), with `bt-hci` 0.11 |
| Crypto API and software backend | Embassy commit [`bd35bd7a7d19147c8bcae9c2eda99b25e597294c`](https://github.com/embassy-rs/embassy/tree/bd35bd7a7d19147c8bcae9c2eda99b25e597294c), stable `rand_chacha` 0.10.0 with default features disabled |
| LoRa | `lora-phy` and `lora-modulation` at [`8131a7b80178d94b29ef9a5bcf7033d9b43ee034`](https://github.com/lora-rs/lora-rs/tree/8131a7b80178d94b29ef9a5bcf7033d9b43ee034), with default and LoRaWAN features disabled |
| Host library | `espflash` 4.7.0, `fs4` 1.1.1, `ctrlc` 3.5.4, `serde` 1.0.230, `serde_json` 1.0.157, `sha2` 0.11.3 |
| Host CLI | `clap` 4.6.10, `env_logger` 0.11.13 |
| Asset tools | `image` 0.25.10, [`resvg` 0.51.0](https://github.com/linebender/resvg/releases/tag/v0.51.0) |
| NFC decoding | `ctap-types` 0.6.0, `cbor-smol` 0.5.2, `heapless` 0.9.4 |

Manifests use full commit hashes for the approved source pins. The
lockfile also preserves Embassy crypto's upstream `unitrait` pin at
[`bb96601b3d293fa27d1ca2891f6ea148e534e433`](https://github.com/embassy-rs/unitrait/tree/bb96601b3d293fa27d1ca2891f6ea148e534e433).
Other direct dependencies use the inventoried stable releases.

## Integration contracts

Only the firmware `radio` feature enables Embassy crypto. The shared
`csprng.rs` module links the software AES-128 ECB, AES-128 CMAC and P-256
ECDH drivers and registers one Embassy RNG backed by ChaCha12. Boot
temporarily enables HAL `TrngSource` with the internal ADC, reads 32 bytes
through `Trng`, seeds ChaCha12, and drops both objects before BLE or Wi-Fi
starts. A bare HAL RNG before wireless startup is insufficient. Unseeded
crypto RNG access panics explicitly. See the selected
[HAL entropy API](https://docs.espressif.com/projects/rust/esp-hal/1.3.0/esp32s3/esp_hal/rng/index.html)
and [upstream passkey example](https://github.com/embassy-rs/trouble/blob/b3d1a3bc95f2f7beb00e18cd9cd480b8e6587f77/examples/esp32/src/bin/ble_bas_peripheral_pass_key.rs).
Passkey display, CDC events, GATT services, RAM-only bonds and Wi-Fi
coexistence remain part of the firmware contract.
The GATT macro uses the Embassy Sync 0.8 mutex re-exported by TrouBLE.
Firmware's own mutexes use Embassy Sync 0.9.

The Wi-Fi driver uses its world-safe country default. The manager applies
the shared 16.5 dBm ceiling after station startup and after every mode
change. It publishes the WPA2 SoftAP as active only once the driver accepts
the ceiling. See the
[filing and schematic references](../.agents/skills/m5stack-papermono-hardware/references/sources.md#wi-fi-transmit-power).

The LoRa wrapper delegates parameter validation, modulation programming and
the masked TX bandwidth workaround to upstream. The Semtech SWL2001 table
enables LDRO at all spreading factors through 31.25 kHz. Chip authority is
catalog `sx1262` Rev 2.2 §13.4.5.2 “LoRa Modulation Parameters” and §15.1.2
“Workaround”. Transport faults and cancellation invalidate readiness and
require shutdown/startup recovery. The BSP owns sequencing and supplies the
readiness checks that the wrapper enforces before TX.
See [CRATES.md](CRATES.md#sx1262-upstream-comparison).

Host hashing keeps the same 64-character lowercase SHA-256 strings for
snapshot identities, manifests, lock names and asset checksums. `fs4` returns
a typed result for the nonblocking lock attempt. Contention refuses
immediately, inherited sessions require the matching ancestor holder, and
dropping the owning session releases the lock. The SVG parser uses the
default `usvg` resolvers, and the asset test compares the encoded bitmaps
and checksum byte for byte with the checked-in files.

## RustSec audit

The ESP upgrade removes the older `esp-sync` paths through `embassy-sync`
0.6 and 0.7. The Bluetooth stacks allow `heapless` 0.9 and now resolve it
alongside NFC. The workspace resolves only `heapless` 0.9.4, which clears
[RUSTSEC-2026-0574](https://rustsec.org/advisories/RUSTSEC-2026-0574.html)
and the related `heapless` unsoundness warnings.

One unsuppressed maintenance warning remains. The firmware build scripts
use `esp-config` 0.9.0 → `serde_yaml` 0.9.34 → `unsafe-libyaml` 0.2.11
([RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449.html)).
Current ESP configuration tooling still requires that YAML parser on the
build host. Updating this chain requires a compatible `esp-config` release
with a maintained parser. See the [upstream manifest](https://github.com/esp-rs/esp-hal/blob/esp-hal-v1.3.0/esp-config/Cargo.toml).

## Reproduce host verification

The [CI workflow](../.github/workflows/ci.yml) runs on Ubuntu 24.04 for
every pull request, push to `main`, and manual dispatch. It uses Rust
1.100.1 for host checks and Xtensa Rust 1.100.0.0 for firmware checks.
[Dependabot](../.github/dependabot.yml) groups weekly Cargo and GitHub
Actions updates by ecosystem.

To run the same locked gate from the repository root, use host Rust
1.100.1 and install `rumdl`, `cargo-machete` and `cargo-audit`. Packaging
the six firmware variants also requires `espflash` 4.7.0.

```shell
. "$HOME/export-esp.sh"
cargo +1.100.1 run --locked --package xtask -- ci
cargo xtask build-fw simple-debug
cargo xtask build-fw simple-debug --no-default-features --features lite
cargo xtask build-fw embassy-debug
cargo xtask build-fw embassy-debug --no-default-features --features lite
cargo xtask build-fw embassy-debug --all-features
cargo xtask build-fw embassy-debug --no-default-features \
  --features touch,panel,orient
```

`ci` runs formatting, host Clippy/tests with default and all features,
16 firmware Clippy configurations, Markdown lint, dependency usage and
RustSec audit. Run `actionlint .github/workflows/ci.yml` to check workflow
changes. Firmware packaging links crypto registrations as well as checking
source APIs. The host crypto harness compiles the exact firmware
glue and exercises uninitialized failure, seeded RNG output, AES/CMAC
vectors and P-256 agreement. LoRa tests exercise the SPI bytes for all eight
spreading factors, ten bandwidths and four coding rates. They also cover
masked workaround bits, validation, transport failures and cancellation
between commands. Asset encoding tests run in a temporary directory and
compare the existing bitmap and checksum.

Minimum-compiler checks and the radio-disabled dependency check:

```shell
cargo +1.88.0 check --locked -p papermono-log -p ssd1677-otp -p m5pm1 \
  -p m5ioe1 -p st25r3916 -p sx1262-phy \
  -p m5stack-papermono-lite -p m5stack-papermono
cargo +1.95.0 test --locked -p papermono-host -p xtask
cargo tree --locked -p embassy-debug-fw --target xtensa-esp32s3-none-elf \
  --no-default-features --features touch,panel,orient -e normal
```

The final tree must omit `trouble-host`, `embassy-crypto`, its software
backend and `rand_chacha`. The lockfile must contain no old P-256 0.13 /
elliptic-curve 0.13 / crypto-bigint 0.5 chain. Audit vulnerabilities must be
zero; maintenance warnings are reported separately without vulnerability
suppression.

All upgrade verification is host-only. Dated live results in the
[hardware measurement ledger](../.agents/skills/m5stack-papermono-hardware/references/measure.md)
predate this stack. Pairing/passkey rendering, coexistence, SoftAP, LoRa
recovery/sustained sessions/timings/TX power, and the ten-partial panel
policy still need appropriate physical verification per SKU. The upgrade
does not close those measurements.

## Verification record

### 2026-12-11 dependency and CI refresh

Host Rust 1.100.1 and Xtensa Rust 1.100.0.0 passed the locked `xtask ci`
gate, including all 16 firmware configurations and 243 tests in each host
feature configuration. The Rust 1.88 board checks, 76 Rust 1.95 host tests,
and `actionlint` also passed. RustSec database revision `9af89d8d` reported
zero vulnerabilities and the one ESP build dependency warning above.

All six images linked and packaged with espflash 4.7.0.

| Image | Features | Payload bytes |
| --- | --- | ---: |
| simple-debug | Default | 90,240 |
| simple-debug | Pruned `lite` | 90,240 |
| embassy-debug | Default | 1,102,752 |
| embassy-debug | Pruned `lite` | 1,000,272 |
| embassy-debug | All | 1,115,520 |
| embassy-debug | `touch,panel,orient`, no defaults | 165,744 |

Each radio-enabled Embassy ELF contains the AES-128 ECB and CMAC drivers,
P-256 ECDH and one RNG registration. The simple and radio-disabled ELFs
omit those registrations. The radio-disabled dependency tree omits TrouBLE
and its crypto dependencies. The host BLE crypto, LoRa SPI/recovery and
Ferris bitmap and checksum tests passed.

### 2026-11-01 dependency refresh

Host-only verification on 2026-11-01 used host Rust 1.99.1 and Espressif
Rust 1.97.0.0. `cargo xtask ci` passed all 16 firmware configurations and
243 tests in each host feature configuration, formatting, Clippy, Markdown
lint across 56 files, dependency usage and audit. Rust 1.88 board checks
and 76 Rust 1.95 host tests also passed. Both local skills passed their
frontmatter validator. A coverage run passed for the changed crates.

All six image variants linked and packaged with espflash 4.7:

| Image | Features | Payload bytes |
| --- | --- | ---: |
| simple-debug | Default | 90,592 |
| simple-debug | Pruned `lite` | 90,592 |
| embassy-debug | Default | 1,119,232 |
| embassy-debug | Pruned `lite` | 1,017,088 |
| embassy-debug | All | 1,129,920 |
| embassy-debug | `touch,panel,orient`, no defaults | 167,712 |

Symbol inspection confirmed AES-128 ECB/CMAC, P-256 ECDH and exactly one
RNG registration in each radio-enabled Embassy image, with no additional
crypto drivers or unresolved crypto symbols. The simple and radio-disabled
images contained no Embassy crypto registrations. The radio-disabled tree
also omitted the new crypto dependencies.

The asset build script accepted a valid copy and rejected a stale SVG,
wrong bitmap size, missing bitmap and missing checksum in a temporary
directory. Encoding preserved the existing bitmap, inverse and checksum.
Hash vectors and lock contention/inheritance/drop regressions passed.

The final audit found **zero vulnerabilities**, removing
[RUSTSEC-2026-0387](https://rustsec.org/advisories/RUSTSEC-2026-0387.html)
(`crypto-bigint` 0.5.5) and
[RUSTSEC-2026-0344](https://rustsec.org/advisories/RUSTSEC-2026-0344.html)
(`ruzstd` 0.8.2). One unsuppressed maintenance warning remains:
[RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449.html),
transitive `unsafe-libyaml` in ESP configuration tooling. No advisory ignore
was added. No device was opened or flashed for these checks.
