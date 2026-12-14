//! Split CDC captures on `simple-debug:`. No heap.
//!
//! USB-Serial/JTAG may glue two records by dropping `\n`. Search for the
//! prefix; do not require a newline between them.

/// On-wire mark, including the colon. [`crate::LOG_PREFIX`] is the token
/// before that colon.
const RECORD_MARK: &str = "simple-debug:";

/// Kind of one `simple-debug:` record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    /// Repeating identity (`hello`).
    Hello,
    /// Git stamp (`git=`).
    Git,
    /// Input sample (`gpio`).
    Gpio,
    /// 1 Hz buttons (`hb`).
    Hb,
    /// Button transition (`edge`).
    Edge,
    /// I2C ACK/NAK sample (`i2c`).
    I2c,
    /// Touch INT / contacts (`touch`).
    Touch,
    /// PDM energy (`mic`).
    Mic,
    /// PCM sample row (`pcm`).
    Pcm,
    /// Panel refresh stamp (`panel`).
    Panel,
    /// Card token (`scene=`).
    Scene,
    /// Frontlight PWM duty (`lamp=`).
    Lamp,
    /// Initial PWM0 and EPD supply-enable readbacks.
    LampCheck,
    /// Buzzer volume percentage (`volume=`).
    Volume,
    /// Lite leftover MCU inputs (`leftover`).
    Leftover,
    /// Wi-Fi scan count (`wifi n=`).
    Wifi,
    /// BLE scan count (`ble n=`).
    Ble,
    /// Gated charge sample (`charge vbat=`).
    Charge,
    /// Sleep arm or abort (`sleep rtc=` / `sleep abort`).
    Sleep,
    /// Wake source (`wake src=`).
    Wake,
    /// Snowflake render benchmark (`snowflake us=`).
    Snowflake,
    /// BLE pairing event (`pair`).
    Pair,
    /// Wi-Fi channel survey report (`wifi_survey`).
    WifiSurvey,
    /// Wi-Fi SoftAP event (`wifi_ap`).
    WifiAp,
    /// Wi-Fi HTTP request log (`wifi_http`).
    WifiHttp,
    /// BMI270 enclosure pose (`imu`).
    Imu,
    /// ST25R3916 NFC IC identity (`nfc`).
    Nfc,
    /// ST25R3916 NFC tag detection report (`nfc_tag`).
    NfcTag,
    /// ST25R3916 NFC smart card application discovery report (`nfc_app`).
    NfcApp,
    /// Stamp LoRa-1262 (SX1262) status (`lora`).
    Lora,
    /// Cached RC standby and park result.
    LoraBoot,
    /// Failed LoRa operation, reason and retry decision.
    LoraFault,
    /// MeshCore session events, signal metrics and directed results.
    MeshCore,
    /// Stamp LoRa-1262 (SX1262) packet transmission report (`lora_tx`).
    LoraTx,
    /// LoRa antenna-control evidence and warnings.
    LoraControl,
    /// LoRa session verification totals and cleanup result.
    LoraSession,
    /// Stamp LoRa-1262 (SX1262) packet reception report (`lora_rx`).
    LoraRx,
    /// Fractional LoRa readings in explicitly scaled integer units.
    LoraMetrics,
    /// Stamp LoRa-1262 (SX1262) US915 channel scan report (`lora_scan`).
    LoraScan,
    /// Prefix matched, first token unknown.
    Unknown,
}

/// One record after the prefix, whitespace trimmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record<'a> {
    /// Classified kind.
    pub kind: LineKind,
    /// Text after `simple-debug:` with leading/trailing ASCII space stripped.
    pub body: &'a str,
}

/// Walk `text` yielding one record per prefix, including glued lines.
pub fn records(text: &str) -> RecordIter<'_> {
    RecordIter { rest: text }
}

/// Iterator over [`Record`] values in a capture.
#[derive(Debug, Clone)]
pub struct RecordIter<'a> {
    rest: &'a str,
}

impl<'a> Iterator for RecordIter<'a> {
    type Item = Record<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let start = self.rest.find(RECORD_MARK)?;
        let after_prefix = start + RECORD_MARK.len();
        let tail = &self.rest[after_prefix..];
        let rel = tail.find(RECORD_MARK).unwrap_or(tail.len());
        let raw = &tail[..rel];
        self.rest = &tail[rel..];
        let body = trim_ascii(raw);
        Some(Record {
            kind: classify(body),
            body,
        })
    }
}

impl Record<'_> {
    /// Value of `key=` in this record, if present.
    #[must_use]
    pub fn field(&self, key: &str) -> Option<&str> {
        field(self.body, key)
    }

    /// True when the record text contains `mac` as a whole-token prefix.
    #[must_use]
    pub fn mentions_mac(&self) -> bool {
        mentions_mac(self.body)
    }
}

/// First `key=value` token in `body` whose key matches.
#[must_use]
pub fn field<'a>(body: &'a str, key: &str) -> Option<&'a str> {
    for token in body.split_ascii_whitespace() {
        let Some((name, value)) = token.split_once('=') else {
            continue;
        };
        if name == key {
            return Some(value);
        }
    }
    None
}

/// Classify the first token of a record body.
#[must_use]
pub fn classify(body: &str) -> LineKind {
    let token = body.split_ascii_whitespace().next().unwrap_or("");
    if token.starts_with("git=") {
        return LineKind::Git;
    }
    if token.starts_with("scene=") {
        return LineKind::Scene;
    }
    if token.starts_with("lamp=") {
        return LineKind::Lamp;
    }
    if token.starts_with("volume=") {
        return LineKind::Volume;
    }
    match token {
        "hello" => LineKind::Hello,
        "gpio" => LineKind::Gpio,
        "hb" => LineKind::Hb,
        "edge" => LineKind::Edge,
        "i2c" => LineKind::I2c,
        "touch" => LineKind::Touch,
        "mic" => LineKind::Mic,
        "pcm" => LineKind::Pcm,
        "panel" => LineKind::Panel,
        "lamp_check" => LineKind::LampCheck,
        "leftover" => LineKind::Leftover,
        "wifi" => LineKind::Wifi,
        "ble" => LineKind::Ble,
        "charge" => LineKind::Charge,
        "sleep" => LineKind::Sleep,
        "wake" => LineKind::Wake,
        "snowflake" => LineKind::Snowflake,
        "pair" | "pair_paint" => LineKind::Pair,
        "wifi_survey" => LineKind::WifiSurvey,
        "wifi_ap" => LineKind::WifiAp,
        "wifi_http" => LineKind::WifiHttp,
        "imu" => LineKind::Imu,
        "nfc" => LineKind::Nfc,
        "nfc_tag" => LineKind::NfcTag,
        "nfc_app" => LineKind::NfcApp,
        "lora" => LineKind::Lora,
        "lora_boot" => LineKind::LoraBoot,
        "lora_fault" | "lora_startup" => LineKind::LoraFault,
        "meshcore" => LineKind::MeshCore,
        "lora_control" => LineKind::LoraControl,
        "lora_session" => LineKind::LoraSession,
        "lora_tx" => LineKind::LoraTx,
        "lora_rx" => LineKind::LoraRx,
        "lora_metrics" => LineKind::LoraMetrics,
        "lora_scan" => LineKind::LoraScan,
        _ => LineKind::Unknown,
    }
}

fn trim_ascii(s: &str) -> &str {
    s.trim_matches(|c: char| c == ' ' || c == '\t' || c == '\n' || c == '\r')
}

fn mentions_mac(body: &str) -> bool {
    for token in body.split_ascii_whitespace() {
        let name = token.split_once('=').map(|(n, _)| n).unwrap_or(token);
        if eq_ignore_ascii(name, "mac")
            || eq_ignore_ascii(name, "iserial")
            || eq_ignore_ascii(name, "bssid")
            || eq_ignore_ascii(name, "irk")
        {
            return true;
        }
    }
    false
}

fn eq_ignore_ascii(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .all(|(l, r)| l.eq_ignore_ascii_case(&r))
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn glued_heartbeats_split_on_prefix() {
        let text = "simple-debug: hb t=1 btn_a=1 btn_b=1simple-debug: hb t=27 btn_a=1 btn_b=1\n";
        let recs: std::vec::Vec<_> = records(text).collect();
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[0].kind, LineKind::Hb);
        assert_eq!(recs[0].field("t"), Some("1"));
        assert_eq!(recs[1].field("t"), Some("27"));
    }

    #[test]
    fn hello_fields_and_no_mac() {
        let text = "simple-debug: hello t=0 image=simple-debug sku=C153-Lite chip=esp32s3 cpu_mhz=80 xtal_mhz=40 reset=chip_power_on\r\n";
        let rec = records(text).next().unwrap();
        assert_eq!(rec.kind, LineKind::Hello);
        assert_eq!(rec.field("image"), Some("simple-debug"));
        assert_eq!(rec.field("sku"), Some("C153-Lite"));
        assert!(!rec.mentions_mac());
    }

    #[test]
    fn git_kind_from_git_equals() {
        let rec = records("simple-debug: git=abc dirty=0\n").next().unwrap();
        assert_eq!(rec.kind, LineKind::Git);
        assert_eq!(rec.field("git"), Some("abc"));
    }

    #[test]
    fn mac_field_is_flagged() {
        let rec = records("simple-debug: hb t=1 mac=aa\n").next().unwrap();
        assert!(rec.mentions_mac());
    }

    #[test]
    fn later_kinds_classify() {
        assert_eq!(
            records("simple-debug: i2c pm1=1 nfc=0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::I2c
        );
        assert_eq!(
            records("simple-debug: touch int=0 n=0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Touch
        );
        assert_eq!(
            records("simple-debug: mic rms=1 peak=2\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Mic
        );
        assert_eq!(
            records("simple-debug: pcm 000 120 -30\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Pcm
        );
        assert_eq!(
            records("simple-debug: panel mode=otp_gray w=800 h=480 busy_rose=1\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Panel
        );
        assert_eq!(
            records("simple-debug: scene=splash\n").next().unwrap().kind,
            LineKind::Scene
        );
        assert_eq!(
            records("simple-debug: lamp=1024\n").next().unwrap().kind,
            LineKind::Lamp
        );
        assert_eq!(
            records("simple-debug: volume=75\n").next().unwrap().kind,
            LineKind::Volume
        );
        assert_eq!(
            records("simple-debug: leftover lora_irq=0 nfc_irq=1 sx_busy=0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Leftover
        );
        assert_eq!(
            records("simple-debug: wifi n=12\n").next().unwrap().kind,
            LineKind::Wifi
        );
        assert_eq!(
            records("simple-debug: ble n=4\n").next().unwrap().kind,
            LineKind::Ble
        );
        assert_eq!(
            records("simple-debug: charge vbat=3921 vin=5080 src=05 chg_en=1 ip=1 then=0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Charge
        );
        assert_eq!(
            records("simple-debug: sleep rtc=10\n").next().unwrap().kind,
            LineKind::Sleep
        );
        assert_eq!(
            records("simple-debug: wake src=20\n").next().unwrap().kind,
            LineKind::Wake
        );
        assert_eq!(
            records("simple-debug: snowflake us=450\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Snowflake
        );
        assert_eq!(
            records("simple-debug: wifi_survey count=10\n")
                .next()
                .unwrap()
                .kind,
            LineKind::WifiSurvey
        );
        assert_eq!(
            records("simple-debug: wifi_ap state=active\n")
                .next()
                .unwrap()
                .kind,
            LineKind::WifiAp
        );
        assert_eq!(
            records("simple-debug: wifi_http req=1 path=/\n")
                .next()
                .unwrap()
                .kind,
            LineKind::WifiHttp
        );
        assert_eq!(
            records("simple-debug: imu pose=Portrait0 x=0 y=-16384 z=0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Imu
        );
        assert_eq!(
            records("simple-debug: nfc ack=1 id=05 rev=1\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Nfc
        );
        assert_eq!(
            records("simple-debug: nfc_tag type=iso14443a atqa=0004 sak=08 len=4 uid=08..2c\n")
                .next()
                .unwrap()
                .kind,
            LineKind::NfcTag
        );
        assert_eq!(
            records("simple-debug: nfc_app app=fido ver=2.0\n")
                .next()
                .unwrap()
                .kind,
            LineKind::NfcApp
        );
        assert_eq!(
            records("simple-debug: lora ack=1 raw=24 mode=2 cmd=2\n")
                .next()
                .unwrap()
                .kind,
            LineKind::Lora
        );
        assert_eq!(
            records("simple-debug: lora_tx freq=915.000 pwr=14 sf=7 bw=125 time_ms=58 status=ok\n")
                .next()
                .unwrap()
                .kind,
            LineKind::LoraTx
        );
        assert_eq!(
            records("simple-debug: lora_rx freq=917.625 rssi=-84 snr=7 len=16 preview=ff..0a\n")
                .next()
                .unwrap()
                .kind,
            LineKind::LoraRx
        );
        assert_eq!(
            records("simple-debug: lora_scan slot=62 freq=917.625 rssi=-84 packets=3\n")
                .next()
                .unwrap()
                .kind,
            LineKind::LoraScan
        );
    }

    #[test]
    fn bssid_and_irk_are_flagged() {
        assert!(records("simple-debug: wifi bssid=aa\n")
            .next()
            .unwrap()
            .mentions_mac());
        assert!(records("simple-debug: ble irk=bb\n")
            .next()
            .unwrap()
            .mentions_mac());
    }
}
