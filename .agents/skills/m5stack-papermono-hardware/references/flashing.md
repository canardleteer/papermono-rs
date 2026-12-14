# USB, flash, PSRAM

How to read a unit: [measure.md](measure.md). Layers:
[sources.md](sources.md). This page is geometry, not a host-tool
cheatsheet. Consuming projects supply their own flash path.

Name `C153` vs `C153-Lite`. USB run- and download-mode on both SKUs
are measured below (`303a:1001`). Flash **size** on both SKUs is
measured (16 MB). Partition tables on both SKUs match UserDemo
`partitions.csv`. Other rows stay official intent until their `nyc-*`
ids close.

| Item | Official / vendor intent | Open |
| --- | --- | --- |
| Flash size | 16 MB | Lite and `C153` **measured** 16 MB (`0x1000000`). JEDEC bytes: [nyc-flash-id](../resources/not-yet-confirmed.md#nyc-flash-id) |
| PSRAM | 8 MB octal; PIO `qio_opi` | Not in `board-info` Features. [nyc-flash-id](../resources/not-yet-confirmed.md#nyc-flash-id) |
| USB | Native pads. Vendor Arduino: CDC on boot | Lite and `C153` run **and** download: `303a:1001`. Native Espressif JTAG/serial |
| Download | Power-button hold ~2 s, red LED blink. ESP32-S3 native USB-Serial/JTAG also supports download entry | Button entry is measured on `C153` and `C153-Lite`. Native USB entry is measured on `C153` |
| Partition table | UserDemo `partitions.csv`; PIO `default_16MB.csv` | Lite and `C153` **measured** match UserDemo CSV (nvs `0x9000`/`0x6000`, phy `0xf000`/`0x1000`, factory `0x10000`/`0xF00000`) |
| Runtime DIO/QIO, CPU MHz | Capability 240 MHz. UserDemo `sdkconfig.defaults`: `CONFIG_ESP_DEFAULT_CPU_FREQ_MHZ_240`, octal SPIRAM, 16 MB flash | [nyc-cpu-flash-runtime](../resources/not-yet-confirmed.md#nyc-cpu-flash-runtime) |
| PHY / NVS | ESP32-S3 typically stores RF cal in NVS; M5 publishes restore images | [nyc-nvs-phy](../resources/not-yet-confirmed.md#nyc-nvs-phy) |

Measured flash length: `0x1000000` (16 MB) across both models. Stock
partition table at `0x8000` matches UserDemo `partitions.csv` (not PIO
`default_16MB.csv`). Do not assume 32 MB flash geometry.

Keep `*.bin` flash images out of git. Do not restore one unit’s
full-chip image onto another until you know NVS contents are not
identity.

## USB (measured)

**PaperMono-Lite (`C153-Lite`), powered on (run mode).** Host
`dmesg` / `lsusb` from a live unit. USB serial string omitted
(it was a MAC-shaped iSerial; do not commit one).

| Field | Value |
| --- | --- |
| SKU | `C153-Lite` |
| Mode | Run (unit on; not download-button) |
| VID:PID | `303a:1001` |
| bcdDevice | `1.01` |
| Manufacturer | Espressif |
| Product | USB JTAG/serial debug unit |
| Speed | Full-speed |
| QinHeng CH343 (`1a86:55d3`) | Not in that log |

**PaperMono-Lite (`C153-Lite`), download mode** (power-button
hold until red LED blinks). Same host `lsusb` / xtask inventory
as run mode. Serial omitted.

| Field | Value |
| --- | --- |
| SKU | `C153-Lite` |
| Mode | Download (red LED blinking) |
| VID:PID | `303a:1001` |
| Manufacturer | Espressif |
| Product | USB JTAG/serial debug unit |
| QinHeng CH343 (`1a86:55d3`) | Not present |

This is native Espressif USB-Serial/JTAG on USB-C, not a
CH343. Vendor Arduino `USB_CDC_ON_BOOT` is still **intent**;
run and download enumeration used the JTAG/serial product
string. UiFlow2 MicroPython defines USB VID `0x303A` and PID
`0x816B` for its PaperMono runtime firmware (Board ID 29,
240 MHz CPU, 8 MB Octal SPIRAM, 16 MB QIO Flash).

Espressif documents download entry through the native USB controller
in [USB Serial/JTAG Controller Console](https://docs.espressif.com/projects/esp-idf/en/stable/esp32s3/api-guides/usb-serial-jtag-console.html#uploading-the-application).
See the [C153 observation](measure.md#usb-and-silicon) for the verified
app write and boot. Use the red button when the USB controller is unavailable.

**Run mode on both SKUs:** one USB device, three interfaces: CDC
comm `02/02`, CDC data `0a/00` (one ACM), vendor JTAG `ff/ff/01`. No
second CDC. No UART0/CH343 USB node. `probe-rs list` on Lite saw
`EspJtag` `303a:1001` in run mode. Probe serial is MAC-shaped; do not
commit it. See the [observed USB IDs](measure.md#usb-and-silicon) for both SKUs.

Prefer a stable by-id node. ACM numbers move. The host user
needs `dialout` (or equivalent). **`cargo xtask monitor` also
needs usbfs** (not just ACM): copy
`host/papermono-host/udev/99-papermono-usb.rules` as in
[xtask.md](../../papermono-rs/references/xtask.md#usbfs-udev-for-monitor).
On Lite, udev by-id embeds the USB iSerial (MAC-shaped). Host
`detect-connected` redacts that token; do not commit a by-id
path.

`303a:1001` is also the usual ESP32-S3 DevKit USB-Serial/JTAG
id. Inventory cannot tell a DevKit from PaperMono. If more than
one such device is plugged in, pass `--port`. Host `classify()`
will treat any `303a:*` as this product when PID is missing from
sysfs.

## PSRAM

Octal 8 MB in the product table. 80 MHz is a firmware config,
not an eFuse field. Gray4 frames belong in PSRAM once size is
confirmed. DMA descriptors stay in internal RAM.

## Do not

- Assume 32 MB flash geometry. Here 16 MB is the documented size.
- Assume `probe-rs` works because the product string says
  JTAG. Run `probe-rs list` on a unit first (`nyc-usb-vid`).
- `erase-flash` before you have a snapshot you accept losing PHY
  for (`nyc-nvs-phy`).
