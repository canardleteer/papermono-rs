//! Host coverage for opt-in and SKU detection in the unattended image.

#[path = "../../firmware/embassy-debug/src/bench_gate.rs"]
mod bench_gate;
#[path = "../../crates/m5stack-papermono-lite/src/profile.rs"]
mod board;

use board::BoardModel;

#[test]
fn bench_requires_feature_exact_build_setting_and_detected_c153() {
    for feature in [false, true] {
        for setting in [
            None,
            Some(""),
            Some("0"),
            Some("true"),
            Some("1 "),
            Some("1"),
        ] {
            for model in [BoardModel::PaperMonoLite, BoardModel::PaperMono] {
                assert_eq!(
                    bench_gate::enabled(feature, setting, model),
                    feature && setting == Some("1") && model == BoardModel::PaperMono
                );
            }
        }
    }
}
