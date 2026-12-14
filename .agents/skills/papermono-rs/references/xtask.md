# cargo xtask

Invoke from the repo root (`cargo xtask <subcommand>`).
`cargo xtask --help` and `cargo xtask <cmd> --help` are the flag
source of truth. Keep this page and
[firmware-snapshot-management.md](../../../../docs/firmware-snapshot-management.md)
in the same change as any CLI change.

Live commands take `--port` or `ESPFLASH_PORT`; if unset they
require exactly one Espressif `303a:1001` and refuse QinHeng
`1a86:55d3` **before** opening a port. `303a:1001` is also the
stock ESP32-S3 USB-Serial/JTAG id on DevKits: two boards on
one host need `--port`. `classify()` treats any `303a:*` as
this product if sysfs PID is missing. Live commands that
connect or listen take the [USB session lock](#usb-session-lock).

Do not open a port unless a human asked. Silicon facts live in
[m5stack-papermono-hardware measure.md](../../m5stack-papermono-hardware/references/measure.md).

## Catalog

| Command | USB? | How to use it |
| --- | --- | --- |
| `detect-connected` | no, unless `--probe` | USB inventory of `303a:1001`. `--all-devices` includes other adapters. iSerial is redacted (`present`). `--probe` is flasher board-info with `NoReset` (prefer power-button download). No MAC printed |
| `backup-factory-firmware` | live dump yes; `--import` no | Uncertain stock: `--name SLUG` or `--as-original`. Write-once under `developer-data/backups/`. Dump length is the measured size. Alias `backup-firmware`. `--import DIR` is host-only (`flash.bin` / `flash-16mb.bin`; refuse `flash-32mb.bin` unless length matches) |
| `confirm-factory-firmware` | yes | Compare live flash to the matching original, or `--capture SLUG`. Writes gitignored divergence JSON. Does not rewrite the snapshot |
| `restore-factory-firmware` | yes | `write_bin` of **that unit's** original, or `--capture SLUG`. Requires `--yes`. Full image at `0x0`, or `--part LABEL`. Never a full-chip erase |
| `flash-app` | yes | Write and verify the `--image FILE` application payload in snapshot **`factory`**. Requires `--yes` and a matching original or `--capture`. `--usb-reset` enters download mode over native USB. `--force` is an original-only override that checks live flash size and factory geometry. Both SKUs use `0x10000` / `0xF00000`. `--boot` attempts a guarded watchdog restart after verification. Short-press red when the board remains in download mode |
| `vet-idle-log` | no | Idle grammar: `hello image=` / `sku=`, at least one `hb`, no `mac`, no `edge`, idle `btn_a=1 btn_b=1`. `--image embassy-debug` for the Embassy image. `--allow-activity` for a busy capture. Parse lives in `papermono-log`. There is no `learn-uart` |
| `ci` | no | Formatting, host Clippy and tests, the [Xtensa Clippy matrix](../../../../xtask/src/ci.rs), Markdown, dependency usage, and RustSec. `--release-firmware` adds link, package, and validation for the default and `lite` variants of both firmware packages |
| `monitor` | yes | USB-Serial/JTAG listen at 115200 via usbfs CDC (no ACM TTY, no `--acm-tty`). Needs the [usbfs udev rule](#usbfs-udev-for-monitor). After a listen, ACM may be gone; `--port /dev/bus/usb/BBB/DDD` from `lsusb` still works. `--reset` is in `--help` as **do not use**: Lite live DTR/RTS left CDC silent. Short-press red. Not download |
| `build-fw` | no | Host-only. Locked `cargo +esp metadata` resolves the target directory, including `CARGO_TARGET_DIR`. Build, package with `espflash save-image`, and check the ESP32-S3 application against the measured 15 MiB `factory` partition. ELF and validated `.bin` land under `xtensa-esp32s3-none-elf/release-fw/` in the target directory |
| `encode-assets` | no | Host-only. Rasterize and pack SVG line art into 1bpp firmware bitmaps (`ferris.1bpp`, `ferris-inv.1bpp`) and record SHA-256 in `ferris-happy-line-art.svg.sha256` |
| `meshcore-check` | yes | C153 passive MeshCore reception under the same session lock. Explicit `--active` adds one signed advert and up to three Direct Pings. Ctrl-C requests shutdown and waits for the park result |

```shell
cargo xtask detect-connected
# cargo xtask detect-connected --all-devices
# cargo xtask detect-connected --probe
# cargo xtask backup-factory-firmware --name stock-lite
# cargo xtask backup-factory-firmware --as-original
# cargo xtask confirm-factory-firmware --capture stock-lite
# cargo xtask restore-factory-firmware --yes --capture stock-lite
# cargo xtask build-fw simple-debug
# cargo xtask build-fw embassy-debug
# cargo xtask build-fw embassy-debug --no-default-features \
#   --features touch
# cargo xtask build-fw embassy-debug --no-default-features \
#   --features touch,mic,radio
# cargo xtask flash-app --image target/xtensa-esp32s3-none-elf/release-fw/simple-debug.bin --yes --capture stock-lite
# cargo xtask flash-app --image target/xtensa-esp32s3-none-elf/release-fw/embassy-debug.bin --yes --force
# cargo xtask vet-idle-log --input idle-simple.log
# cargo xtask encode-assets
# cargo xtask ci
# cargo xtask ci --release-firmware
# cargo xtask monitor --for 20 --output idle-simple.log
```

`idle-simple.log` is gitignored. `flash-app` needs a `save-image`
payload; run `cargo xtask build-fw` first. `--force` is for an
already-copied original when the device identity does not match; it
still requires all originals to match live flash size and agree on
factory geometry.

`--usb-reset` uses the flasher library's download entry sequence on native
Espressif USB-Serial/JTAG. The live board and snapshot are matched before
writing. Use the red power-button hold if USB entry is unavailable.
[Espressif USB download guidance](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-guides/usb-serial-jtag-console.html#uploading-the-application).

The watchdog restart uses the flasher library's ESP32-S3 USB and strap
checks. A completed request confirms that the reset was sent. Observe the
expected `hello` on CDC to confirm the app boot.
[Espressif watchdog guidance](https://docs.espressif.com/projects/esptool/en/latest/esp32s3/troubleshooting.html#leaving-download-mode-in-usb-serial-jtag-mode).

## GitHub Actions

The [CI workflow](../../../../.github/workflows/ci.yml) runs checksum-pinned
`actionlint` with ShellCheck before installing the toolchains. The
`Host and Xtensa` job runs the full host and Xtensa gate on pull requests.
Pushes to `main` and manual dispatch also install the pinned `espflash`
binary and pass `--release-firmware`. Each application is validated before
the next feature variant can replace its output. The log reports bytes used
and free in the stock factory partition.

### Maintainer review

- Check that the rule protecting `main` requires pull requests and the
  `Host and Xtensa` status check, blocks force pushes, and restricts
  deletion. [GitHub ruleset options](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)
- Verify that a failed workflow run sends a notification to the maintainers
  who handle CI failures. Confirm the configured subscription and delivery
  destination against an actual failure. [GitHub Actions notifications](https://docs.github.com/en/actions/concepts/workflows-and-actions/notifications-for-workflow-runs)

## Intentional xtask scope exclusions

The following xtask features are excluded by design:

| Excluded item | Rationale |
| --- | --- |
| Live `learn-uart` YAML, `learn-uart-only`, `diff-learn-uart` | Intentional: parse and `vet-idle-log` only |
| `simple-debug --features operator` | Attended session not needed on USB-Serial/JTAG |
| `flash-app --allow-unknown-layout` | Lite factory geometry is known (`0x10000` / `0xF00000`) |
| `monitor --acm-tty` | Papermono is usbfs CDC. ACM DTR is unreliable |

## USB session lock

`papermono_host::try_acquire` is the **one** exclusive USB session
for this board. Inventory without `--probe` does not take it.

## usbfs udev for `monitor`

Backup / confirm / restore talk to the ACM node. `dialout` is
enough for those. **`monitor` claims usbfs** so Linux `cdc-acm`
never opens the TTY (that can assert DTR and reset the S3).

Copy
[99-papermono-usb.rules](../../../../host/papermono-host/udev/99-papermono-usb.rules)
to `/etc/udev/rules.d/`:

```shell
sudo cp host/papermono-host/udev/99-papermono-usb.rules \
  /etc/udev/rules.d/
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Unplug and replug. Stay in `dialout` (re-login if you just
joined the group). Then:

```shell
lsusb | grep 303a:1001
# Bus 003 Device 013 → /dev/bus/usb/003/013
ls -l /dev/bus/usb/003/013
```

Expect `crw-rw---- 1 root dialout`. `00B/00D` in older notes
were placeholders; zero-pad the **Bus** and **Device** from
`lsusb` to three digits. `root root` `crw-rw-r--` is still
denied.

## Contracts

Do not add a Cargo `runner`. Do not put a device path in tracked
source. xtask may use the `espflash` library for region read/write
only; never a full-chip erase, never `espflash flash`.

Never commit a MAC address, serial number, USB serial string, NVS
blob, flash image, dump SHA, or unit-id. `developer-data/` is
gitignored on purpose (`backups/` and `confirm-records/`).
Confirm stdout prints a unit-id; do not paste it. Persist fills
`MANIFEST.app0_desc` only when a partition is labeled `app0`.
Lite stock uses `factory` (no `otadata`); that field stays empty
even though the factory slice has an ESP-IDF app descriptor.
