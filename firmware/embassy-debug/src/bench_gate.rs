//! The unattended bench requires an explicit build setting and detected C153.

use crate::board::BoardModel;

/// True only for the literal opt-in value. The firmware uses this before
/// discovery to decide whether to defer Wi-Fi and BLE initialization.
pub(crate) fn requested(setting: Option<&str>) -> bool {
    setting == Some("1")
}

/// Require the Cargo feature, build setting, and run-time SKU. The model
/// starts as C153-Lite until the I2C probe identifies C153.
pub(crate) fn enabled(feature: bool, setting: Option<&str>, model: BoardModel) -> bool {
    feature && requested(setting) && model == BoardModel::PaperMono
}
