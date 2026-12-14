//! Bluetooth card state shared by the ESP32-S3 radio worker and the canvas.

/// Status of advertising or of the currently active BLE connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlePairStatus {
    /// The BLE controller is starting or reopening connectable advertising.
    Starting,
    /// The controller has started advertising as PaperMono and can accept a peer.
    Advertising,
    /// A peer is connected and security negotiation is in progress.
    Connected,
    /// The active link is waiting for the peer to enter the six-digit passkey.
    Pairing(u32),
    /// The active link is encrypted after pairing or a bonded reconnect.
    Success,
    /// The card requested a disconnect and the controller has yet to confirm it.
    Disconnecting,
    /// The radio or pairing attempt failed.
    Failed(BleFailReason),
    /// The firmware was built without the BLE worker.
    #[allow(dead_code)]
    Disabled,
}

impl BlePairStatus {
    /// A tap may close a live link while security is pending or established.
    pub(crate) const fn can_disconnect(self) -> bool {
        matches!(self, Self::Connected | Self::Pairing(_) | Self::Success)
    }
}

/// Leave the current BLE frame on the panel for a quick local disconnect.
/// Start showing progress after half a second while HCI and advertising settle.
const DISCONNECT_PROGRESS_MS: u64 = 500;

/// Reason shown when a BLE attempt fails or the controller stops.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BleFailReason {
    /// The peer cancelled or entered an incorrect passkey.
    PasskeyEntryFailed,
    /// The devices could not confirm the key from the pairing exchange.
    ConfirmValueFailed,
    /// Security negotiation timed out or the peer left during PIN entry.
    Timeout,
    /// The peers could not agree on the required security properties.
    AuthenticationRequirements,
    /// The peer or controller limited repeated pairing attempts.
    RepeatedAttempts,
    /// The controller or peer rejected the encryption key for this link.
    KeyRejected,
    /// The BLE host received a security event outside its expected sequence.
    SecurityState,
    /// The controller, BLE host, or peer rejected the operation.
    Other,
}

impl BleFailReason {
    /// Concise text for the e-paper card and existing CDC failure reports.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PasskeyEntryFailed => "Passkey entry failed / canceled",
            Self::ConfirmValueFailed => "Confirm value mismatch",
            Self::Timeout => "Pairing timed out / disconnected",
            Self::AuthenticationRequirements => "Auth requirements not met",
            Self::RepeatedAttempts => "Too many attempts (rate limit)",
            Self::KeyRejected => "Encryption key rejected",
            Self::SecurityState => "Unexpected security event",
            Self::Other => "Bluetooth operation failed",
        }
    }
}

/// The card status and the revision for which a rendered action is valid.
/// Keeping them together lets the radio reject touches on a previous link.
#[derive(Clone, Copy)]
pub(crate) struct BleCardState {
    /// The status the UI should show on its next paint.
    pub(crate) status: BlePairStatus,
    /// Advanced on each change so a redraw and a touch refer to the same status.
    pub(crate) revision: u32,
    /// Monotonic time when the worker requested HCI link closure.
    disconnect_at_ms: Option<u64>,
}

impl BleCardState {
    /// The controller has yet to confirm that advertising is running at boot.
    pub(crate) const fn new() -> Self {
        Self {
            status: BlePairStatus::Starting,
            revision: 0,
            disconnect_at_ms: None,
        }
    }

    /// Publish a real state change and invalidate actions painted earlier.
    pub(crate) fn update(&mut self, status: BlePairStatus) -> bool {
        if self.status == status && self.disconnect_at_ms.is_none() {
            return false;
        }
        self.disconnect_at_ms = None;
        self.status = status;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Accept a Disconnect tap only for the live link shown by that paint.
    pub(crate) const fn accepts_disconnect(self, painted_revision: u32) -> bool {
        self.revision == painted_revision
            && self.status.can_disconnect()
            && self.disconnect_at_ms.is_none()
    }

    /// Reserve the link for teardown after checking the completed frame's revision.
    pub(crate) fn begin_disconnect(&mut self, revision: u32, now_ms: u64) -> bool {
        if !self.accepts_disconnect(revision) {
            return false;
        }
        self.disconnect_at_ms = Some(now_ms);
        true
    }

    /// Return the pixels the UI should show and the revision of their action.
    /// Keep the previous pixels while the controller closes a quick link.
    pub(crate) fn visible(self, now_ms: u64) -> (BlePairStatus, u32) {
        let status = match self.disconnect_at_ms {
            Some(start) if now_ms.saturating_sub(start) >= DISCONNECT_PROGRESS_MS => {
                BlePairStatus::Disconnecting
            }
            _ => self.status,
        };
        (status, self.revision)
    }

    /// A peer disappearing during PIN entry is a pairing failure. An explicit
    /// local disconnect keeps its progress deadline until advertising restarts.
    pub(crate) fn disconnected(self) -> Result<(), BleFailReason> {
        if self.disconnect_at_ms.is_none() && matches!(self.status, BlePairStatus::Pairing(_)) {
            return Err(BleFailReason::Timeout);
        }
        Ok(())
    }
}
