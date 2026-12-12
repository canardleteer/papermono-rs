# Sensors, mic, RGB

I2C devices share GPIO47/48. See the [pin map](pin-map.md) and
[observed device roster](measure.md#shared-peripherals).

## BMI270

Official / schematic `0x68`. Sheet default if SDO is to GND
(`0x69` if SDO to VDDIO). INT1 goes to M5PM1 G4 (wake), not to
a raw ESP32 GPIO. Do not drive an ESP pin
as IMU INT. Any-motion wake through the PMIC is documented
Arduino intent; UserDemo `configureBmi270AnyMotion` tries
`0x68` then `0x69` and maps any-motion to INT1
([user-demo.md](user-demo.md)). Confirm on a unit:
[nyc-pm1-wake](../resources/not-yet-confirmed.md#nyc-pm1-wake).
`C153-Lite` reported `imu_id=24`. Read `CHIP_ID` separately on `C153`.

### Enclosure orientation (embassy-debug `orient`)

Sticky-rs-style dominant-axis classify (0.70 g threshold) lives in
`m5stack-papermono-lite::imu`. Face-up / face-down keep the last
in-plane page. Firmware draws in `PageRotation` page space and maps
into the fixed USB-C-down 480×800 framebuffer.

With the `C153-Lite` panel facing the operator, −X maps to `Portrait0`
(USB-C down), +X to `Portrait180`, +Y to `Landscape0` (USB-C right), and
−Y to `Landscape180` (USB-C left). Keep the existing page on ±Z.

Init uses the Bosch standard 8 KiB `bmi270_config_file`
(`bmi270_config.SOURCE.md`) with `INIT_ADDR_0`/`INIT_ADDR_1`
addressing — not the maximum-FIFO variant blob (that upload
leaves raw XYZ at zero). `INTERNAL_STATUS` is register `0x21`
(not `0x19`). Soft-reset → disable adv power-save → load
config → check status bit0 → enable accel.

Embassy-debug `orient` nav: three consecutive IMU polls must
agree on a new page before remapping (`IMU_STABLE_POLLS`), and
button edges are handled before IMU so a hold flip does not
steal Prev/Next.

## RX8130CE

Official / schematic `0x32`. The Epson extract’s address bits
are garbled — do not invent a 7-bit from it. I2C up to 400 kHz.
INT to M5PM1 G0. L0 keeps RTC on battery. Timer wake is
documented
([nyc-pm1-wake](../resources/not-yet-confirmed.md#nyc-pm1-wake)).
Read-only `FLAG` (`0x1D`): C153-Lite reported `rtc_flag=31`.
Catalog id `rx8130ce`, Register Table Flag
Register bits `[7:0]` `VBLF` / `0` / `UF` / `TF` / `AF` /
`RSF` / `VLF` / `VBFF`. `0x31` is `UF|TF|VBFF`. Do not
write `SEC`. The C153 roster confirms address ACK only; a
`FLAG` read remains open.

Registers: cache id `rx8130ce`. UserDemo uses four bytes of
user RAM from register base `0x20` (battery UI mode in index
0; brightness + mute in index 1). That packing is firmware
NVRAM, not a datasheet map.

## PDM microphone

Part: LMD4737T261-AC02. CLK GPIO45, DAT GPIO46, enable M5IOE1
`PYG12`. These are separate from the ESP32-S3 USB pads (GPIO19/20).

Rate / slot / hole energy:
[nyc-pdm-mic](../resources/not-yet-confirmed.md#nyc-pdm-mic).
On `C153-Lite`, the 16 kHz right slot captured a tone through the case
opening. The factory demo's `hal_mic.cpp` configures `I2S_NUM_0`, 16 kHz,
`input_only_right`, `PYG12` off then on before `M5.Mic.begin`.
Hold `PYG12` off when unused so the capsule is not
half-powered. After `Hal::initRgb`, UserDemo leaves `PDM_EN` **high**
until the mic app toggles it.

GPIO45/46 are also strapping pins (WPD). Do not treat PDM bring-up
as a power latch.

## RGB LED

Three dies. Red: M5PM1 `LED_EN_PP` (no PWM; register `0x13` bit `0x20`
enables push-pull drive, and register `0x06` bit `0x10` sets output
level; see
[LED_PaperMono_Class.cpp](https://github.com/m5stack/M5Unified/blob/8530f5377d782e4a25a6c482de2e71c3f75ca8eb/src/utility/led/LED_PaperMono_Class.cpp)).
Green: M5IOE1 PYG8 PWM channel 2. Blue: M5IOE1 PYG9 PWM channel 3.
Official: adjustable color range is limited because red is not PWM.
[nyc-rgb-led](../resources/not-yet-confirmed.md#nyc-rgb-led).
Factory demo / M5Unified PWM: 5 kHz, 8-bit duty.

After power-on, red follows M5PM1 default (download-mode blink
uses this die).

On `C153-Lite`, clearing `PWR_CFG.LED_EN_PP` extinguishes the red status
LED, and setting it turns it back on. Firmware clears it during button
light sleep.
