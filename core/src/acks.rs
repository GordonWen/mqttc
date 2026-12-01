//! Outgoing publish acknowledgement bookkeeping.
//!
//! A QoS 1/2 SEND row passes three hand-offs before it can be resolved: mqttc
//! gives the publish to rumqttc (`Queued`), rumqttc reports the packet id it
//! actually wrote (`AwaitingAck` / `AwaitingComp`), and the broker's
//! PUBACK / PUBREC / PUBCOMP closes it. [`AckTracker`] owns the tables for those
//! hand-offs plus the two timeout sweeps; turning a resolved row into a log
//! entry stays with `AppRuntime` in [`crate::runtime`].
//!
//! Binding a packet id to a row is positional by necessity: rumqttc's
//! `Outgoing::Publish` carries only the packet id, with no topic or payload to
//! correlate on, so the n-th id belongs to the n-th row still waiting. Rows are
//! therefore never dropped from the queue early — see [`AckTracker::stale_queued`].

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// How long a QoS 1/2 SEND row waits for its broker ack before we flag the
/// result as unknown. The row stays put: mqttc never retransmits on its own.
pub(crate) const ACK_TIMEOUT: Duration = Duration::from_secs(15);

/// Per-connection tables tracking outgoing publishes from "handed to rumqttc"
/// to "resolved or timed out".
#[derive(Default)]
pub(crate) struct AckTracker {
    /// SEND rows waiting for rumqttc's `Outgoing::Publish(pkid)` event, in
    /// publish order.
    pending_pub: VecDeque<u64>,
    /// When each still-`Queued` row was handed to rumqttc, so the sweep can stop
    /// reporting a packet id that never arrived.
    queued_at: HashMap<u64, Instant>,
    /// Broker packet id → SEND row.
    pub_by_pkid: HashMap<u16, u64>,
    /// Written-at time per outgoing packet id (ack elapsed + timeout).
    ack_at: HashMap<u16, Instant>,
}

impl AckTracker {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Nothing in flight: no row waiting for an id and no id waiting for an ack.
    /// Lets the caller skip the timeout sweep entirely.
    pub(crate) fn is_idle(&self) -> bool {
        self.ack_at.is_empty() && self.queued_at.is_empty()
    }

    /// Record a QoS 1/2 SEND row handed to rumqttc but not written yet.
    pub(crate) fn queue(&mut self, seq: u64, now: Instant) {
        self.pending_pub.push_back(seq);
        self.queued_at.insert(seq, now);
    }

    /// rumqttc wrote a packet: bind `pkid` to the oldest row still waiting for
    /// one. `None` means no row was waiting, i.e. this publish is not one we
    /// logged (it went out while capture was paused, or came from elsewhere).
    pub(crate) fn bind(&mut self, pkid: u16, now: Instant) -> Option<u64> {
        let seq = self.pending_pub.pop_front()?;
        self.queued_at.remove(&seq);
        self.pub_by_pkid.insert(pkid, seq);
        self.ack_at.insert(pkid, now);
        Some(seq)
    }

    /// The row a packet id belongs to, without ending the tracking: QoS 2 needs
    /// it again between PUBREC and PUBCOMP.
    pub(crate) fn row_of(&self, pkid: u16) -> Option<u64> {
        self.pub_by_pkid.get(&pkid).copied()
    }

    /// Stop tracking `pkid` and report how long it was in flight, in milliseconds.
    pub(crate) fn finish(&mut self, pkid: u16) -> Option<u64> {
        self.pub_by_pkid.remove(&pkid);
        self.ack_at
            .remove(&pkid)
            .map(|at| at.elapsed().as_millis() as u64)
    }

    /// Rows still `Queued` past [`ACK_TIMEOUT`]: rumqttc accepted the publish but
    /// never wrote it (inflight window full, link stalled), so no ack can arrive
    /// for it and the row must stop being reported as "queued".
    ///
    /// Deliberately leaves the row in the queue — if the packet id does turn up
    /// later it still binds to this row and overwrites the timeout, while
    /// dropping it here would shift every later ack onto the wrong row.
    pub(crate) fn stale_queued(&self, now: Instant) -> Vec<u64> {
        self.queued_at
            .iter()
            .filter(|(_, at)| now.duration_since(**at) >= ACK_TIMEOUT)
            .map(|(seq, _)| *seq)
            .collect()
    }

    /// Take a stale row off the `Queued` clock once the caller has reported it.
    /// The row stays in [`AckTracker::pending_pub`]; see [`Self::stale_queued`].
    pub(crate) fn forget_queued(&mut self, seq: u64) {
        self.queued_at.remove(&seq);
    }

    /// Packet ids in flight past [`ACK_TIMEOUT`], as `(pkid, row, elapsed ms)`.
    pub(crate) fn overdue(&self, now: Instant) -> Vec<(u16, u64, u64)> {
        self.ack_at
            .iter()
            .filter_map(|(pkid, at)| {
                let elapsed = now.duration_since(*at);
                if elapsed < ACK_TIMEOUT {
                    return None;
                }
                let seq = *self.pub_by_pkid.get(pkid)?;
                Some((*pkid, seq, elapsed.as_millis() as u64))
            })
            .collect()
    }

    /// Stop tracking `pkid` after it timed out.
    pub(crate) fn forget(&mut self, pkid: u16) {
        self.ack_at.remove(&pkid);
        self.pub_by_pkid.remove(&pkid);
    }

    /// Forget everything and return every row that was still unresolved, so the
    /// caller can mark them "result unknown" before the link drops or a new
    /// session replaces it. Nothing is retransmitted.
    pub(crate) fn clear(&mut self) -> Vec<u64> {
        let rows: Vec<u64> = self
            .pending_pub
            .drain(..)
            .chain(self.pub_by_pkid.drain().map(|(_, seq)| seq))
            .collect();
        self.ack_at.clear();
        self.queued_at.clear();
        rows
    }

    /// Push a row's `Queued` clock into the past. Only tests need to reach the
    /// real timeout instead of waiting it out.
    #[cfg(test)]
    pub(crate) fn backdate_queued(&mut self, seq: u64, by: Duration) {
        if let Some(at) = self.queued_at.get_mut(&seq) {
            *at -= by;
        }
    }

    /// Push a packet id's written-at clock into the past; see
    /// [`AckTracker::backdate_queued`].
    #[cfg(test)]
    pub(crate) fn backdate_written(&mut self, pkid: u16, by: Duration) {
        if let Some(at) = self.ack_at.get_mut(&pkid) {
            *at -= by;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_hands_packet_ids_to_rows_in_publish_order() {
        let mut acks = AckTracker::new();
        let now = Instant::now();
        acks.queue(10, now);
        acks.queue(11, now);
        assert_eq!(acks.bind(1, now), Some(10));
        assert_eq!(acks.bind(2, now), Some(11));
        // An id for a publish we never logged must not invent a row.
        assert_eq!(acks.bind(3, now), None);
        assert_eq!(acks.row_of(2), Some(11));
        assert_eq!(acks.row_of(3), None);
    }

    #[test]
    fn a_queued_row_only_goes_stale_after_the_timeout() {
        let mut acks = AckTracker::new();
        let start = Instant::now();
        acks.queue(10, start);
        assert!(acks.stale_queued(start + ACK_TIMEOUT / 2).is_empty());
        assert_eq!(acks.stale_queued(start + ACK_TIMEOUT), vec![10]);
        // Reporting it stale must not consume the slot: a late id still binds here.
        acks.forget_queued(10);
        assert_eq!(acks.bind(7, start + ACK_TIMEOUT), Some(10));
    }

    #[test]
    fn overdue_reports_the_row_and_how_long_it_waited() {
        let mut acks = AckTracker::new();
        let start = Instant::now();
        acks.queue(10, start);
        acks.bind(1, start);
        assert!(acks.overdue(start + ACK_TIMEOUT / 2).is_empty());
        let due = acks.overdue(start + ACK_TIMEOUT + Duration::from_millis(40));
        assert_eq!(due.len(), 1);
        let (pkid, seq, ms) = due[0];
        assert_eq!((pkid, seq), (1, 10));
        assert!(ms >= 15_040, "elapsed {ms} ms should cover the wait");
        acks.forget(pkid);
        assert!(acks.overdue(start + ACK_TIMEOUT).is_empty());
        assert!(acks.is_idle());
    }

    #[test]
    fn clear_returns_every_unresolved_row_once() {
        let mut acks = AckTracker::new();
        let now = Instant::now();
        acks.queue(10, now);
        acks.queue(11, now);
        acks.bind(1, now); // row 10 written, awaiting its ack
        acks.queue(12, now);
        acks.bind(2, now); // row 11 written, awaiting its ack
        let mut rows = acks.clear();
        rows.sort_unstable();
        assert_eq!(rows, vec![10, 11, 12]);
        assert!(acks.is_idle());
        assert!(acks.clear().is_empty());
    }

    #[test]
    fn finish_ends_tracking_and_reports_the_elapsed_time() {
        let mut acks = AckTracker::new();
        let start = Instant::now();
        acks.queue(10, start);
        acks.bind(1, start);
        // QoS 2 keeps the row between PUBREC and PUBCOMP, so `row_of` must not
        // end the tracking — only `finish` does, and only once.
        assert_eq!(acks.row_of(1), Some(10));
        assert!(acks.finish(1).is_some());
        assert_eq!(acks.row_of(1), None);
        assert_eq!(acks.finish(1), None);
        assert!(acks.is_idle());
    }
}
