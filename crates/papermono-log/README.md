# papermono-log

Host-tested USB-Serial/JTAG log contract for the PaperMono
firmware images (`firmware/simple-debug` and
`firmware/embassy-debug`). The wire prefix stays
`simple-debug:`.

This crate owns the line format. The Xtensa images map pins and
print. No MAC, BSSID, IRK, USB serial, or flash identifiers.

Kinds (CRLF on the wire):

```text
simple-debug: hello t=0 image=simple-debug sku=C153-Lite chip=esp32s3 cpu_mhz=80 xtal_mhz=40 reset=chip_power_on
simple-debug: git=<hash> dirty=<0|1>
simple-debug: gpio boot=1 pmic_irq=0 tp=0 ioe=1 busy=0
simple-debug: leftover lora_irq=0 nfc_irq=0 sx_busy=0
simple-debug: hb t=12 btn_a=1 btn_b=0
simple-debug: edge t_ms=1250 btn_a=1->0
simple-debug: i2c pm1=1 ioe=1 ioe_addr=4f rtc=1 rtc_flag=00 imu=1 imu_id=24 tp=1 nfc=0 chg=0 tf=1 ack=32,38,4f,68,6e nak=50,6f,75
simple-debug: touch int=0 n=0
simple-debug: mic rms=12 peak=40
simple-debug: panel mode=otp_orient w=800 h=480 busy_rose=1
simple-debug: scene=splash
simple-debug: lamp=1024
simple-debug: wifi n=12
simple-debug: ble n=4
simple-debug: charge vbat=3921 vin=5080 src=05 chg_en=1 ip=1 then=0
simple-debug: snowflake us=450
simple-debug: pair pin=123456
simple-debug: wifi_survey count=10 ch1=2 ch6=5 ch11=2 other=1
simple-debug: wifi_ap state=active ssid=PaperMono-AP pass=mono2026 ip=192.168.4.1
simple-debug: wifi_http req=1 path=/ src=192.168.4.2
simple-debug: imu pose=Portrait0 x=0 y=-16384 z=0
simple-debug: nfc ack=1 id=05 rev=1
simple-debug: nfc_tag type=iso14443a atqa=0004 sak=08 len=4 uid=08..2c
simple-debug: nfc_app app=fido ver=2.0
simple-debug: lora ack=1 raw=24 mode=2 cmd=2
simple-debug: lora_tx freq=915.000 pwr=14 sf=7 bw=125 time_ms=58 status=ok
simple-debug: lora_rx freq=917.625 rssi=-84 snr=7 len=16 preview=ff..0a
simple-debug: lora_scan slot=62 freq=917.625 rssi=-84 packets=1
```

`hello image=` is `simple-debug` or `embassy-debug`. Split glued
CDC lines on `simple-debug:` as well as newline.

`Scene` carousel (embassy-debug buttons A/B): `splash` →
`lora_scan` → `lora` → `nfc` → `wifi_ap` → `wifi_survey` →
`bluetooth` → `legend` → `shapes` → `tones` → `targets`.
SoftAP CDC may include the fixed demo SSID/password; do not add
foreign MAC/BSSID/IRK fields. `imu` lines (when `--features
orient`) report enclosure pose plus raw BMI270 XYZ for axis
calibration. `nfc_tag` lines mask middle UID bytes on serial for
user privacy. `nfc_app` lines report discovered smart card
applications (FIDO CTAP, PIV, OpenPGP Card, or ISO-DEP). `lora_tx`
lines report user-controlled test ping
bursts (+14 dBm bench-safe). `lora_rx` lines report packet sniffer
captures with first and last preview bytes. `lora_scan` lines
report US915 channel energy sweeps and packet detections.

`hello` / `git` / `gpio` repeat every 10 s so a late CDC attach
still sees identity. Heartbeat is 1 Hz. Edges are 50 ms polls.

## LoRa confirmation records

`LoraControlSample` formats `lora_control`: phase, verification cadence,
TX attempts, checks, expected level, output mode, push-pull drive, latch,
sampled level and failure reason. Unavailable evidence is `unknown`.
Failures set `warning=1`. `LoraSessionSample` formats `lora_session` with
attempt/check/failure counters and the cleanup result. Both line kinds
are classified by the host parser and tested with fixed buffer limits.
These records describe digital control evidence. RF validation requires hardware
measurements.

`lora_metrics` preserves packet RSSI in half-dBm and SNR in quarter-dB units
using scaled integers. `lora_rx` and `lora_scan` keep their whole-unit formats.
The host parser recognizes the typed metrics record; formatting is tested at
maximum field widths against its fixed buffer capacity.

The C153 Embassy image also reports MeshCore session events, the cached
LoRa boot outcome, and operation-specific radio faults. The lamp check
contains digital PWM0 and EPD supply-enable readbacks.
