# External skills and sources

External projects provide code examples and evidence scoped to their reported
units and procedures. Cite the source revision when relying on a specific
detail. See [hardware observations](../references/measure.md).

## FreeInk SDK

[Free-Ink/freeink-sdk](https://github.com/Free-Ink/freeink-sdk) is a
third-party e-reader SDK. Its
PaperMono profile is in `FREEINK_DEVICE_PAPERMONO` and
`PaperMonoBoard.h`.

Its profile describes 800×480, three-level grayscale, host-authored LUTs,
1-bit SDMMC, and M5PM1/M5IOE1 rail sequencing. Official PaperMono docs specify
480×800, four gray levels, SDMMC DAT0–DAT3, and recommend the manufacturer's
OTP refresh example because PaperMono M5GFX waveforms are currently unstable.
See the [source comparison](../references/sources.md).

## PaperMono code examples

| Project | Useful coverage |
| --- | --- |
| [paper_name_plate](https://github.com/ciniml/paper_name_plate/tree/7eac75dfc9a8c34509e383fd256473cf95bc5b52) | Bare-metal Rust, NFC card emulation, and BLE |
| [free-ink-on-paper-mono](https://github.com/MagicCube/free-ink-on-paper-mono/tree/34cc879427d5fc0b35f6af5084d4e7a003457665) | Lite-oriented FreeInk interface examples |
| [SeeSeeBook](https://github.com/LuoIsHere/SeeSeeBook/tree/368379ed4dd4d9920bc0e30f438c203d0f5cae17) | ESP32-S3 e-reader, SD-backed books, touch, and display |
| [PaperMono shopping list](https://github.com/seamusc/papermono-shopping-list/tree/d5196df4ddf1edea0ace5ffe1aa7aab152136d6a) | Web-backed application and synchronization |
| [PaperMono Launcher](https://github.com/MingRZou/PaperMono-Launcher/tree/daf3edcee4f8669e2adf7a58bc174d62e4e40f42) | Hardware-oriented launcher work |
| [PaperMonoCalendar](https://github.com/EggUncle/PaperMonoCalendar/tree/53385729b35249c4fe4f8a3f2d7ded6ad2de5696) | Calendar, BLE activity tiles, clock, and RTC sync |
| [Nostos](https://github.com/osprey74/Nostos/tree/74790af8c6232df6cd22318cf38cf697e32590d5) | Offline navigation and custom radio data |
| [dayring-mono](https://github.com/MagicCube/dayring-mono/tree/6e89d28140d16a8eda5878b26504fe88cbdadc23) | PaperMono application platform |
| [crossplay-papermono](https://github.com/fperuzzo72/crossplay-papermono/tree/8dc6bf2048bf7cc2d1811ec156547c5596f0604b) | Reader firmware bring-up |

Read source and SKU configuration before reusing a pin, power, display, or
panel-refresh claim. Similar screen dimensions and an SSD1677 part number do
not establish matching electrical wiring or safe waveforms. Generic board
guides in search results may combine PaperMono details with another board's
buttons, touch controller, RTC, or buzzer.

See the [official source catalog](../references/catalog.md) for wiring and
electrical limits.
