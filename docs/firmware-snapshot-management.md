# Firmware snapshot management

How to capture, confirm, and restore a PaperMono (`C153`) or
PaperMono-Lite (`C153-Lite`) without destroying data you cannot
get back.

Hazard rules stay in the hardware skill
[safety.md](../.agents/skills/m5stack-papermono-hardware/references/safety.md)
(`docs/SAFETY.md` is a symlink). This page is the operator
manual. Flag catalog:
[`.agents/skills/papermono-rs/references/xtask.md`](../.agents/skills/papermono-rs/references/xtask.md).

Do not commit `developer-data/`. Do not print MAC addresses or
USB serials in issues or chat. Keep snapshots under `developer-data/`.

## Honest limit

A snapshot is **this unit’s bytes**, bound by SHA-256 of the USB
iSerial (and MAC hash when `--probe` has run). It is not a
factory-reset image you can share.

- The ESP32-S3 Wi-Fi/BLE MAC address is permanently burned into
  physical eFuses at the factory, and standard ESP-IDF
  automatically performs RF calibration on boot into NVS when
  wiped. However, taking a snapshot preserves the exact stock
  partition layout, vendor demo binaries, and device state
  without needing external restore packages.
- Never `erase-flash`. Never `espflash flash` (default bootloader
  and table).
- Do not assume an arbitrary partition offset like `0x90000`.
- Dump length is the **measured** flash size (official 16 MB →
  `0x1000000`). Refuse `flash-32mb.bin` unless that length
  matches.
- Official factory demo firmware
  ([M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo))
  `partitions.csv` matches the table at `0x8000` on both SKUs.
  PlatformIO uses a different partition table.
  [Measured flash geometry](../.agents/skills/m5stack-papermono-hardware/references/measure.md#factory-flash).

## Two snapshot kinds

| Kind | Path | When |
| --- | --- | --- |
| Original | `developer-data/backups/original/<unit-id>/` | You passed `--as-original` on uncertain stock. Write-once |
| Capture | `developer-data/backups/captures/<unit-id>/<slug>/` | `--name SLUG`. Named “what is on the chip now” |

`unit-id` on disk is `id-<8 hex>` of a bind hash (persist does
not pass the raw iSerial into the directory name). `unit_id()`
can still emit `lite-<last4>` if a caller supplies the serial;
colon-bearing MAC-shaped iSerials fail `validate_unit_id`. Bind
confirm / restore by the hashes, not by the directory name.

There is **no** in-repo factory catalog. Treat stock as uncertain.

## On-disk tree

Each snapshot directory has:

- `flash.bin` and `flash-<n>mb.bin` when the length is exact MiB
- `bootloader.bin`, `partition-table.bin`, `part-*.bin`
- optional `chunks/`
- `board-info.txt` (MAC redacted; may include `MAC sha256:`)
- `SHA256SUMS`
- `MANIFEST.json` (schema `papermono-firmware-snapshot/v1`)

The dest tree is sealed read-only after persist.

Confirm writes JSON under
`developer-data/confirm-records/<unit-id>/divergence-<unix>.json`
on every run, including a match. That file has unit-id and
region SHA-256. Do not commit it or paste it.

## Operator steps

Hold red ~2 s until blink (download), then:

```shell
cargo xtask backup-factory-firmware --name SLUG
cargo xtask confirm-factory-firmware --capture SLUG
# cargo xtask restore-factory-firmware --yes --capture SLUG
```

Use `--capture SLUG` for a `--name` dump. Without it the tool
looks under `original/` (still untested). Confirm does not
rewrite the snapshot. Stdout names a unit-id; do not paste it.

If an original was copied into this workspace from elsewhere,
`flash-app --force` can skip original-to-unit identity matching.
Use it only after checking the copied snapshot; it proceeds only
when every local original matches the live flash size and has the
same safe `factory` offset and size. It cannot be used with
`--capture`, does not relax image validation, and still requires
`--yes`.

Run-mode listen (needs
[usbfs udev](../.agents/skills/papermono-rs/references/xtask.md#usbfs-udev-for-monitor)):

```shell
cargo xtask monitor --for 20 --output idle-simple.log
```

Stock factory demo firmware
([M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo))
is silent. Custom images print `simple-debug:` lines.
`flash-app --usb-reset` requests download mode through the native USB
controller before checking the live unit's identity.
`flash-app --boot` attempts an ESP32-S3 watchdog restart after the
factory write verifies. Short-press the red button once if the board
stays in download mode. Confirm the app on CDC before issuing another
flash command. Use the red button to recapture on C153-Lite.
