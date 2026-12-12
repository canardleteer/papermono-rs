# Official docs and firmware catalog

This page is a map, not a pinout. Pins and rails stay in the
other reference files. Do not copy pin numbers from other board
pages like M5Paper (IT8951).

When official pages disagree with each other or with community
sources, name both sides ([sources.md](sources.md)); the skill
user weighs them. See the [product-page snapshots](../resources/official-html/SOURCE.md).

## Official documentation

| Page | URL |
| --- | --- |
| PaperMono (`C153`) | https://docs.m5stack.com/en/core/PaperMono |
| PaperMono-Lite (`C153-Lite`) | https://docs.m5stack.com/en/core/PaperMono-Lite |
| Product-page snapshots | [Source catalog](../resources/official-html/SOURCE.md) |
| Product SKU aliases (UserDemo README) | https://docs.m5stack.com/en/products/sku/C153 and https://docs.m5stack.com/en/products/sku/C153-LITE |
| Product PDF (C153) | https://m5stack.oss-cn-shenzhen.aliyuncs.com/resource/docs/static/pdf/static/en/core/PaperMono.pdf |
| Product PDF (C153-Lite) | https://m5stack.oss-cn-shenzhen.aliyuncs.com/resource/docs/static/pdf/static/en/core/PaperMono-Lite.pdf |
| Shop (C153) | https://shop.m5stack.com/products/m5papermono-with-lora-nfc-800x480-3-97-eink-display |
| Shop (C153-Lite) | https://shop.m5stack.com/products/papermono-lite-dev-kit-800x480-3-97-e-ink-display |
| Stamp LoRa-1262 | https://docs.m5stack.com/en/stamp/Stamp_LoRa-1262 |
| M5Unified (`develop`) | https://github.com/m5stack/M5Unified |
| Arduino M5PM1 / M5IOE1 | https://docs.m5stack.com/en/arduino/papermono/m5pm1_m5ioe1 |
| UiFlow2 flash | https://docs.m5stack.com/en/uiflow2/papermono/program |
| M5Unified LED driver | https://github.com/m5stack/M5Unified/blob/8530f5377d782e4a25a6c482de2e71c3f75ca8eb/src/utility/led/LED_PaperMono_Class.hpp |
| UiFlow2 MicroPython board config | https://github.com/m5stack/uiflow-micropython/tree/587e134c61b31431335351e04ebfc05f69064bb7/m5stack/boards/M5STACK_PaperMono |
| M5Unified Power IP2315 gate sequence | https://github.com/m5stack/M5Unified/blob/8530f5377d782e4a25a6c482de2e71c3f75ca8eb/src/utility/Power_Class.cpp#L72-L96 |
| Schematic PDF (C153) V0.6.2 2026-05-22 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522.pdf |
| Schematic PDF (C153-Lite) V0.6.2 2026-05-22 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522.pdf |
| Model size PDF (C153) | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/C153_PaperMono_model_size.pdf |
| Model size PDF (C153-Lite) | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/C153-Lite_PaperMono-Lite_model_size.pdf |

Schematic PDFs are cache ids `papermono-schematic` and
`papermono-lite-schematic` in
[datasheets.md](../resources/datasheets.md) (**V0.6.2,
2026-05-22**). Walk the PDF pages (or the gallery PNGs), not
only the extract (wires drop). Nets absorbed there and in
[pin-map.md](pin-map.md).

## Pin maps (HTML, living)

Official pin tables live under the **PinMap** heading on the
same product pages. This skill’s [pin-map.md](pin-map.md) is
absorbed from those tables plus the schematic. Re-read the
HTML when a net or SKU row looks stale.

| SKU | Page | PinMap notes |
| --- | --- | --- |
| `C153` | https://docs.m5stack.com/en/core/PaperMono | E-Paper, Touch, microSD, HMI, KEY, Audio, M5PM1, M5IOE1, **RFID**, **LoRa** |
| `C153-Lite` | https://docs.m5stack.com/en/core/PaperMono-Lite | Same headings **without** RFID and LoRa; still has IP2315 / M5IOE1 notes |

Product PDFs (`papermono-product` /
`papermono-lite-product`) also carry pin tables and can lag
the HTML.

## Schematics

The product pages link the schematic PDFs and matching gallery images.

**PaperMono (`C153`)** — six pages (HTML carousel 1/6):

| Page | URL |
| ---: | --- |
| PDF | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522.pdf |
| 1 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_01.png |
| 2 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_02.png |
| 3 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_03.png |
| 4 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_04.png |
| 5 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_05.png |
| 6 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1267/PaperMono_SCH_V0.6.2_20260522_page_06.png |

**PaperMono-Lite (`C153-Lite`)** has a four-sheet PDF. The
[live carousel](https://docs.m5stack.com/en/core/PaperMono-Lite#schematics)
links numbered PNGs 02–05. The numbered OSS set also includes PNG 01,
for five available PNGs.

| Page | URL |
| ---: | --- |
| PDF | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522.pdf |
| 1 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522_page_01.png |
| 2 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522_page_02.png |
| 3 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522_page_03.png |
| 4 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522_page_04.png |
| 5 | https://m5stack-doc.oss-cn-shenzhen.aliyuncs.com/1268/PaperMono-Lite_PRJ_V0.6.2_20260522_page_05.png |

PNG 01 is the revision-history title block (V0.6.2, title-block
date `26/5/21`, filename date `20260522`). PNG 05 is the HMI
sheet, also sheet 4 of the PDF. It marks the RFID and LoRa
blocks `NC` and identifies `PYB_NFC_EN` as a spare GPIO.
See the [C153-Lite pad observations and open routing checks](pin-map.md#lite-leftover-pads).
The [datasheet cache](../resources/datasheets.md) retains both artifacts
for checking wires and annotations.

## Official Arduino examples

Use the M5Stack tutorials for board setup and peripheral sequences.
Consult the linked build instructions for Arduino package requirements.
Per-SKU hardware observations are in [measure.md](measure.md).

| Topic | Current M5Stack page | Notes relevant to this skill |
| --- | --- | --- |
| Display | [PaperMono Display](https://docs.m5stack.com/en/arduino/papermono/display) | Exercises four grayscale modes; product page still warns M5GFX waveforms are unstable |
| Buttons | [PaperMono Button](https://docs.m5stack.com/en/arduino/papermono/button) | Uses BtnA / BtnB through M5Unified |
| Touch | [PaperMono Touchscreen](https://docs.m5stack.com/en/arduino/papermono/touch) | Current example requests two points and documents active range X 5–475, Y 5–795; two-point operation on our Lite unit remains unmeasured |
| IMU | [PaperMono IMU](https://docs.m5stack.com/en/arduino/papermono/imu) | M5Unified sample reads accelerometer and gyro |
| Microphone | [PaperMono Microphone](https://docs.m5stack.com/en/arduino/papermono/mic) | GPIO45/46, PYG12, 16 kHz right channel; matches the pin map and current firmware intent |
| microSD | [PaperMono microSD](https://docs.m5stack.com/en/arduino/papermono/microsd) | Enables PYG14 and configures CLK, CMD, DAT0–DAT3 with `SD_MMC.setPins` |
| NFC | [PaperMono NFC](https://docs.m5stack.com/en/arduino/papermono/nfc) | M5IOE1 PYG4 enables the NFC module; C153-only |
| LoRa | [PaperMono LoRa](https://docs.m5stack.com/en/arduino/papermono/lora) | C153 rail-first 200/100/200 ms reset sequence; PM1 G2 power, IOE1 PYG10 reset / PYG2 antenna, HSPI/SPI3 on SCK39/MISO40/MOSI38/NSS41. RX antenna LOW and TX requested-22/displayed-16 dBm remain [source conflicts](sources.md#papermono-lora-antenna-and-power-conflicts) |
| Buzzer | [PaperMono Buzzer](https://docs.m5stack.com/en/arduino/papermono/buzzer) | M5Unified speaker API |
| Power management | [M5PM1 and M5IOE1](https://docs.m5stack.com/en/arduino/papermono/m5pm1_m5ioe1) | Clarifies L1–L3B are independently powered from L0, with wake and timer examples |
| Wakeup | [PaperMono Wakeup](https://docs.m5stack.com/en/arduino/papermono/wakeup) | Separate light-sleep and deep-sleep examples; not a measurement of our sleep paths |
| Build and flash | [Compiling and Flashing Arduino Examples](https://docs.m5stack.com/en/arduino/papermono/program) | Current board-selection and download-mode instructions |

## Firmware you can actually run

| Firmware | Kind | Notes |
| --- | --- | --- |
| [M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo) | Official ESP-IDF eval | MIT. One ELF with runtime SKU detection. [Factory demo HAL](user-demo.md) |
| [M5PaperMono-OTP-Demo](https://github.com/m5stack/M5PaperMono-OTP-Demo) | Official ESP-IDF OTP | MIT. Direct SSD1677 OTP partial, mono full, and four-gray example for `DEPG0397BBS770F3HP-XM`. [Command sequences at `c7c0255`](https://github.com/m5stack/M5PaperMono-OTP-Demo/blob/c7c02554f89fd06f80d988b805b2a59050c78a46/components/EDP_OTP_LUT_demo/src/EDP_OTP_LUT_demo.cpp) |
| [M5PaperMono-PowerDemo](https://github.com/m5stack/M5PaperMono-PowerDemo) | Official ESP-IDF power tests | Vendor current measurements for PM1 shutdown, wake, display, radio, and frontlight at two battery voltages |
| [M5GFX](https://github.com/m5stack/M5GFX) | Official Arduino / IDF component | Provides `Panel_SSD1677_4Gray`. The product documentation recommends OTP over MCU waveforms |
| [M5Unified](https://github.com/m5stack/M5Unified) | Official Arduino / IDF component | `board_M5PaperMono` sources describe PMIC, SDMMC, charger, and RTC behavior. C++ intent, not Rust API or measured silicon |
| [M5PM1](https://github.com/m5stack/M5PM1) / [M5IOE1](https://github.com/m5stack/M5IOE1) | Official drivers | Driver examples for power and I/O. Board `0x4F` is distinct from the chip UM's `0x6F`–`0x76` samples |
| [M5Stack UiFlow board configuration](https://github.com/m5stack/uiflow-micropython/tree/300e3ccde6314bcc30d03f05e33d05872e888e72/m5stack/boards/M5STACK_PaperMono) | Official | Declares 8 MB OPI PSRAM and 16 MB flash in the board configuration |
| UiFlow2 / M5Burner | Official | Flash `PaperMono` or `PaperMono-Lite` image for that SKU |
| Easyloader “User Demo” | Official binary | Linked from the product page |
| Factory reset firmware | Official binary | Linked from the product page. Does not close `nyc-nvs-phy` |
| CrossPoint e-reader | Partner | Linked from the product page as “PaperMono CrossPoint E-Reader” |
| FreeInk `PAPERMONO` | Third-party | [external.md](../resources/external.md) |

SKU: use the image intended for that SKU. UserDemo is one binary
that **skips** NFC/LoRa apps when `Hal::hasNfcHardware()` is false;
that is not a license to init those chips on Lite. Do not
assume a `C153` **UiFlow2 / Easyloader** image is safe on
Lite.

## Native ESP-IDF (no Arduino)

OTP-Demo is the panel path to read first (built-in OTP
`0x22` bytes, no MCU LUT). UserDemo is the HAL path
(Arduino-on-IDF; M5GFX `Panel_SSD1677_4Gray`; see
[user-demo.md](user-demo.md)). This repository does not add
an IDF project.
