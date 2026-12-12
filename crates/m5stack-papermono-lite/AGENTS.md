# m5stack-papermono-lite

Shared board types for PaperMono-Lite (`C153-Lite`) and the
nets both SKUs share. Chip registers live in `m5pm1`,
`m5ioe1`, and `ssd1677-otp`. This crate keeps board nets,
official 480×800 geometry, `otp_ram_to_usb_down`,
`PageRotation` / `page_to_framebuffer`, BMI270 accel
bring-up + sticky-style `classify` (Lite: USB-C down = −X),
`RefreshMode` (HTML `epd_*` catalog), FT M5GFX
`decode_m5gfx` (not a FocalTech map), lamp gutter, and
GPIO42 LEDC window. Firmware call site is
`display::OtpRefresh`; `display::mono_full_due` requires a mono full
refresh after ten partials or when the baseline is missing, including
same-card redraws. No `esp-hal`. No LUT. No NFC. No
LoRa. Hardware skill `touch.md` / `display.md` /
`sensors.md`.

`display::set_gray_page` writes page pixels into the USB-down
planes. `display::panel::OtpPanel` checks plane sizes and owns
OTP row packing, BUSY completion, and baseline recovery. Host
fixtures check bytes through the production path for all four rotations.

Firmware maps `pins::*` onto HAL pins in one place. Do not init NFC or
LoRa from an image that depends only on this crate. Leftover pads:
hardware skill `nyc-lite-nfc-pads` / `nyc-lite-lora-pads`. SKU split
(two crates, not a `lite` feature): [crates/AGENTS.md](../AGENTS.md).

Live-ask, never-erase, and flash I/O: root
[AGENTS.md](../../AGENTS.md). Pin map:
[m5stack-papermono-hardware](../../.agents/skills/m5stack-papermono-hardware/SKILL.md).

## Agent Documentation Standards

Maintain this file according to the [AGENTS.md standard](https://agents.md/),
and keep it portable across compatible agent clients, without
assumptions about user-specific paths or session state.
