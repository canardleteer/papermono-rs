//! Completed-view tracking for the single owner of the e-paper controller.

/// The visible inputs that supplied the last frame with confirmed BUSY pulses.
/// Its lifetime is independent of the panel driver's monochrome OTP baseline.
pub(crate) struct PaintedView<V> {
    /// Cleared before any new SPI sequence so a failed write can be retried.
    last: Option<V>,
}

impl<V: Eq> PaintedView<V> {
    /// At boot, glass contents are unknown, even if a previous image survives.
    pub(crate) const fn new() -> Self {
        Self { last: None }
    }

    /// Return whether a write is necessary. From this point, only a completed
    /// BUSY rise and fall can make the new frame eligible for reuse.
    pub(crate) fn begin(&mut self, view: &V) -> bool {
        if self.last.as_ref() == Some(view) {
            return false;
        }
        self.invalidate();
        true
    }

    /// Record the exact captured inputs used to compose the two SPI planes.
    pub(crate) fn complete(&mut self, view: V) {
        self.last = Some(view);
    }

    /// Forget the view after writes outside the card painter or before sleep.
    pub(crate) fn invalidate(&mut self) {
        self.last = None;
    }
}
