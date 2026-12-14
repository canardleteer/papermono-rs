# Hardware observations

Observations apply to the listed SKU and test conditions. See the
[source hierarchy](sources.md#precedence) and
[open measurements](../resources/not-yet-confirmed.md). Keep device identifiers
and snapshot data out of shared documentation.

## USB and silicon

| Item | SKU | Observation |
| --- | --- | --- |
| Run and download USB | C153, C153-Lite | Full-speed Espressif USB-Serial/JTAG `303a:1001`, `bcdDevice` 1.01. The power-button hold reaches download mode when the small red LED blinks. See [USB interfaces](flashing.md#usb-measured). |
| Native USB download entry | C153 | The native USB-Serial/JTAG sequence reached ROM download from a running Embassy image. The app write verified and a watchdog restart returned Embassy CDC output. See [download entry](flashing.md#usb-measured). |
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

## C153 Embassy bench

One USB-connected `C153` ran Embassy Debug at `1577a02` with
`PAPERMONO_BENCH=1`, CPU retention support, BLE modem sleep, and Wi-Fi
fast-path flash placement. A fresh 16 MiB snapshot preceded a verified
factory-partition write. The guarded watchdog restart was requested and
the expected app revision appeared on CDC with `reset=chip_power_on`,
an 80 MHz CPU, and a 40 MHz crystal.

The system I2C roster reported ACK at `0x32`, `0x38`, `0x4F`, `0x50`,
`0x68`, and `0x6E`. It reported NAK at `0x6F` and at isolated IP2315
`0x75`. RX8130CE returned `FLAG=0x26` and BMI270 returned
`CHIP_ID=0x24`. The M5PM1 PWM0 readback matched duty 1024, zero during
sleep, and 1024 restored. The expander sampled `EPD_VDD_ENABLE` high at
each read. With the regular UI idle, CDC showed `boot=1 pmic_irq=0 tp=1
ioe=1 busy=0` and low LoRa and NFC IRQ inputs.

| Paint | OTP mode | Completed GPIO18 BUSY pulses | Elapsed |
| --- | --- | ---: | ---: |
| Splash | `MonoFull` | 2 | 5,813 ms |
| Shapes | `Partial` | 1 | 2,020 ms |
| Tones | `GrayFull` | 1 | 5,285 ms |
| Sleep notice | `MonoFull` | 2 | 5,784 ms |

The ESP32-S3 RTC timer woke all ten 250 ms light sleeps before Wi-Fi and
BLE started. Deadline overshoot across five trials was 678–793 µs
before CPU retention installation and 1,157–1,186 µs after installation.
CDC reconnected and replayed all ten results. The trials used the
sleep notice and lamp sequence with USB attached.

The initial SX1262 discovery emitted `reason=chip` and confirmed
shutdown. The subsequent passive receive returned without a packet in
5,589 ms including startup and shutdown. One US915 sweep completed in
2,861 ms. Both sessions confirmed shutdown and sampled GPIO21 high
while parked. GPIO4 was high with interrupt listening and pending
state clear after each session. The isolated guard cancellation armed
GPIO4 and left it high with listening and pending state clear.

The passive Wi-Fi survey returned 17 APs in 4,069 ms. The spare USB
Wi-Fi adapter associated in 2.818 s and obtained a DHCP lease 5.628 s
after activation. The wired default route stayed in place.
BlueZ on `hci0` used the fresh CDC passkey and paired in 6.666 s.
It read the encrypted token, disconnected, and reconnected in
1.250 s. The token read succeeded again after reconnect.

With BLE advertising, 20 of 20 HTTP requests succeeded. With the
encrypted BLE link active, 18 of 20 succeeded and two TCP connections
were refused. The JSON request counter matched CDC for every successful
response. Percentiles use successful requests with nearest-rank
selection and a 125 ms pause after each request.

| SoftAP HTTP | Successful requests | p50 | p95 |
| --- | ---: | ---: | ---: |
| Before BLE connected | 20/20 | 49.332 ms | 261.412 ms |
| With BLE connected | 18/20 | 32.691 ms | 208.721 ms |

The three-minute SoftAP window returned to station mode in 180.098 s
including shutdown, with 38 requests reported on CDC. The splash paint
completed and nine heartbeats followed over 8.008 s. The temporary
Wi-Fi profile and BLE bond were removed and both host adapters were
restored.

The host-only placement comparison used the same bench profile and
features. Flash placement reduced `.rwtext.wifi` from 51,356 to
27,052 bytes. The application binaries were 1,127,152 bytes with RAM
placement and 1,126,304 bytes with flash placement. The board ran
the flash-placement image.

Button gestures, glass appearance and ghosting, RF output, and
battery current remain open for an attended check.

## Bluetooth reconnect

On a USB-connected `C153` running the interactive Embassy image with BLE
modem sleep enabled, a Linux desktop completed fresh passkey pairing after
the app flash. It then read the encrypted token on three saved-bond
reconnects. CDC reported `pair state=bond_encrypted` each time. One link
stayed open through 65 seconds idle and served another encrypted read.
Advertising resumed after each desktop disconnect.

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

### MeshCore diagnostics

On a USB-connected C153 running Embassy Debug after a verified factory
application write, `lora_boot` reported RC standby on the first attempt
and confirmed parking. The cached result was visible to a late USB
monitor. In the preceding bench firmware, the first status probe had
reported `reason=chip` after antenna readback, and a later receive session
had started successfully.

On 910.525 MHz, 62.5 kHz, SF7, CR 4/5, a 60-second passive window ended
with zero TX attempts. The active window reported one completed zero-hop
advert transmission and one pre-TX antenna check. Both windows counted
zero received packets and reported `parked=1`. With no verified peer
heard, the host sent zero Direct Pings. A separate passive window ended
on USB Stop with `reason=host parked=1`. Shutdown confirmed antenna
output mode and push-pull drive with low latch and sampled level.

On the same `C153` profile, the operator confirmed that a directed TRACE
from a live MeshCore peer triggered a reply during MeshCore Test.
Peer-side advert reception and outgoing Direct Pings from the USB
check remain open.
