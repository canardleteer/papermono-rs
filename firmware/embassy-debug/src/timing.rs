//! Deadlines for sampling and reporting from the Embassy monotonic clock.

/// A periodic deadline relative to the caller's task or navigation start.
///
/// Delayed calls consume at most one deadline and resume on the original
/// cadence, even after a long display update or light sleep.
pub(crate) struct PeriodicDeadline {
    next_ms: Option<u64>,
    period_ms: u32,
}

impl PeriodicDeadline {
    /// Schedules the first observation after `delay_ms` and repeats every
    /// `period_ms`. A zero delay permits an observation on the first poll.
    ///
    /// Panics if the period is zero.
    pub(crate) const fn new(period_ms: u32, delay_ms: u32) -> Self {
        assert!(period_ms > 0);
        Self {
            next_ms: Some(delay_ms as u64),
            period_ms,
        }
    }

    /// Tests a real clock reading and advances to the next future deadline
    /// when due. If another deadline cannot fit in the clock range, the
    /// schedule ends.
    pub(crate) fn take_due(&mut self, elapsed_ms: u64) -> bool {
        let Some(next_ms) = self.next_ms else {
            return false;
        };
        if elapsed_ms < next_ms {
            return false;
        }

        let period_ms = u64::from(self.period_ms);
        let until_next_ms = period_ms - (elapsed_ms - next_ms) % period_ms;
        self.next_ms = elapsed_ms.checked_add(until_next_ms);
        true
    }
}

/// Bounds elapsed milliseconds or seconds to the CDC timestamp field width.
pub(crate) fn cdc_timestamp(elapsed: u64) -> u32 {
    u32::try_from(elapsed).unwrap_or(u32::MAX)
}
