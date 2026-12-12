# Hardware observations

Observations apply to the listed SKU and test conditions. See the
[source hierarchy](sources.md#precedence) and
[open measurements](../resources/not-yet-confirmed.md). Keep device identifiers
and snapshot data out of shared documentation.

## USB and silicon

| Item | SKU | Observation |
| --- | --- | --- |
| Run and download USB | C153, C153-Lite | Full-speed Espressif USB-Serial/JTAG `303a:1001`, `bcdDevice` 1.01. The power-button hold reaches download mode when the small red LED blinks. See [USB interfaces](flashing.md#usb-measured). |
| SoC | C153, C153-Lite | ESP32-S3 revision v0.2, 40 MHz crystal, Wi-Fi and BLE. |
| Flash | C153, C153-Lite | 16 MB from the flasher. JEDEC manufacturer bytes and PSRAM remain open. |
| Secure boot and flash encryption | C153, C153-Lite | Disabled on the observed units. `SPI_BOOT_CRYPT_CNT` read zero. |
| Firmware CDC | C153-Lite | Both examples reported an 80 MHz CPU and 40 MHz crystal. With the panel off, the idle input levels were `boot=1 pmic_irq=0 tp=0 ioe=1 busy=0`. The factory image has no `simple-debug:` stream. |

## Factory flash

Both SKUs have the same stock partition table at `0x8000`.

| Entry | Offset | Length |
| --- | --- | --- |
| `nvs` | `0x9000` | `0x6000` |
| `phy_init` | `0xF000` | `0x1000` |
| `factory` | `0x10000` | `0xF00000` |

The table matches the official
[M5PaperMono-UserDemo](https://github.com/m5stack/M5PaperMono-UserDemo)
`partitions.csv`. The stock app descriptor reports `PaperMono-UserDemo`,
ESP-IDF `v5.5.1`, and `c78f6c5-dirty` on both SKUs. Full-chip confirmation
matched the captured image on both SKUs, including after a restore on
`C153-Lite`. See [snapshot instructions](../../../../docs/firmware-snapshot-management.md).

## Shared peripherals

| Item | SKU | Observation |
| --- | --- | --- |
| System I2C | C153 | `0x32`, `0x38`, `0x4F`, `0x68`, `0x6E` ACK. With `PYG4` asserted, the ST25R3916 at `0x50` reported type `0x05`, revision 2, and detected an ISO14443-A card. |
| System I2C | C153-Lite | `0x32`, `0x38`, `0x4F`, `0x68`, `0x6E` ACK. `0x50`, `0x6F`, and isolated IP2315 at `0x75` NAK. BMI270 reported `imu_id=24`, RX8130CE reported `rtc_flag=31`, and the empty slot reported `tf=1`. |
| Touch | C153-Lite | One-finger input, 5–475 × 5–795 in portrait. GPIO4 asserts low for touch data and can go high during a slide. See [touch](touch.md). |
| Panel | C153-Lite | OTP grayscale displays four levels. `Partial` advances marks, and `MonoFull` clears both planes. Running `Partial` after `GrayFull` left the old image visible. See [display](display.md). |
| Frontlight | C153-Lite | M5PM1 G3 `PWM0` controls brightness with `EPD_VDD` enabled. `PWM1` left the lamp constant. See [power and sleep](power-and-sleep.md). |
| Power and charge | C153-Lite | A short press resets, a hold reaches download blink at about 2 s, and a double press with USB unplugged turns the unit off. M5PM1 reports battery and VIN from USB. IP2315 did not ACK in the gated charge check. Charge current and done indication remain open. |
| Sleep and wake | C153-Lite | Button-triggered ESP32-S3 light sleep and GPIO2/3 wake worked. The PMIC trial did not establish an RTC-triggered cold boot. See [power and sleep](power-and-sleep.md). |
| Microphone | C153-Lite | The right slot at 16 kHz captured an acoustic tone through the case opening. Slot comparison, polarity, and rail settling remain open. See [sensors](sensors.md). |
| Wi-Fi and BLE | C153-Lite | Listen-only scan counts, DisplayOnly passkey pairing, and WPA2 association with DHCP and JSON HTTP were observed with a diagnostic image. RF output and behavior with the configured Wi-Fi ceiling remain open. |
| Unpopulated radio inputs | C153-Lite | GPIO5/6/21 sampled low as inputs without pulls. Pad routing remains open. See [pin map](pin-map.md). |

## LoRa

On `C153`, the SX1262 responds in RC standby. A normal async receive session
confirmed PYG2 output mode, push-pull drive, and high latch and sample at
startup. Shutdown confirmed low latch and sample with the same mode and drive
and reported `checks=2 failures=0 cleanup=ok`. The receiver decoded one
controlled 18-byte packet at 917.625 MHz. See the
[module wiring and lifecycle contract](../resources/stamp-lora-1262.md).

A peer decoded a diagnostic ping from `C153`. Physical output power,
startup timing, sustained sessions, and failure recovery remain open.
[LoRa bench checks](../resources/not-yet-confirmed.md#nyc-lora-session-recovery).
