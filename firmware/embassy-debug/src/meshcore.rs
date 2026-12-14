//! Allocation-free MeshCore adverts and single-target TRACE exchanges. The
//! SX1262 session owns SPI3 and uses this module only after a CRC-checked RX.
//! [Upstream packet layout](https://github.com/meshcore-dev/MeshCore/blob/main/docs/packet_format.md)
//! and [TRACE dispatch](https://github.com/meshcore-dev/MeshCore/blob/main/src/Mesh.cpp)
//! define the wire format. The host harness exercises the same codec calls.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use meshpkt_rs::{
    encode_packet_into, Advert, AdvertAppData, NodeType, Packet, Path, Payload, PayloadType,
    RouteType, ADVERT_HAS_NAME, CURRENT_PAYLOAD_VERSION,
};

/// Maximum MeshCore radio frame, including routed packets (MeshCore.h).
pub(crate) const FRAME_BYTES: usize = 255;
/// Length of the header and path descriptor, excluding optional transport codes.
const HEADER_BYTES: usize = 2;
/// Size of the optional pair of transport codes.
const TRANSPORT_BYTES: usize = 4;
/// MeshCore Ed25519 public-key size and timestamp width.
const ADVERT_SIGNED_HEADER: usize = 32 + 4;
/// Signature position ends here in the on-air advert payload.
const ADVERT_APP_OFFSET: usize = ADVERT_SIGNED_HEADER + 64;
/// App data limit in upstream MeshCore.h.
const MAX_ADVERT_APP: usize = 32;
/// Advertise as a named chat node so MeshCore clients can display the identity.
const NODE_NAME: &[u8] = b"PaperMono";
/// The TRACE tag and auth code are two little-endian u32 fields, followed by flags.
const TRACE_HEADER: usize = 4 + 4 + 1;
/// Upstream TRACE uses the low two bits for the log2 of the hash length.
const TRACE_SIZE_MASK: u8 = 0b11;
/// Direct Ping uses a single byte from the peer's public key by default.
const PING_FLAGS: u8 = 0;
/// Maximum number of bytes in a supported TRACE target prefix (2^3).
const MAX_TRACE_PREFIX: usize = 8;
/// Host-active diagnostics may probe up to three distinct verified radio peers.
pub(crate) const MAX_PINGS: usize = 3;
/// Peers must have been heard directly on this profile in the past two minutes.
const PEER_MAX_AGE_SECS: u64 = 120;
/// Bounded boot-local cache. Live entries are retained to preserve collision evidence.
const PEER_SLOTS: usize = 16;
/// The minimum TRACE plus reply airtime on this profile limits a 60-second window
/// to fewer than 320 exchanges. A full table suppresses further replies.
const REPLAY_SLOTS: usize = 320;

/// Radio action selected by the screen, bench or USB command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Receive and count packets without authorizing any RF transmission.
    Listen,
    /// Send one advert and open the directed TRACE response window.
    Test,
    /// Run Test and send one directed TRACE to each selected peer.
    Active,
}

impl Mode {
    /// Stable mode token for USB diagnostics.
    pub(crate) const fn token(self) -> &'static str {
        match self {
            Self::Listen => "listen",
            Self::Test => "test",
            Self::Active => "active",
        }
    }

    /// Only an active test may transmit an advert or answer a TRACE.
    pub(crate) const fn transmits(self) -> bool {
        matches!(self, Self::Test | Self::Active)
    }
}

/// Retry only the first transient failure, after confirming the radio is parked.
pub(crate) const fn retry_startup(attempt: u8, transient: bool, parked: bool) -> bool {
    attempt == 1 && transient && parked
}

/// Complete cleanup even if a packet operation failed. Its error takes
/// precedence on CDC, but a failed park can never produce a successful end.
pub(crate) async fn park_after<T, E>(
    result: Result<T, E>,
    park: impl core::future::Future<Output = bool>,
    unverified: E,
) -> (Result<T, E>, bool) {
    let parked = park.await;
    let result = if parked {
        result
    } else {
        result.and(Err(unverified))
    };
    (result, parked)
}

/// The Unix clock used only for signed adverts. Anchor the source epoch to
/// boot uptime, accept host UTC, and keep successive adverts increasing.
pub(crate) struct AdvertClock {
    /// UTC seconds at the monotonic anchor.
    epoch: u32,
    /// Uptime seconds when UTC was sampled, or zero for the build epoch.
    anchor: u64,
    /// Last emitted timestamp for the current boot identity.
    last: Option<u32>,
}

impl AdvertClock {
    /// Start with the source build epoch and zero elapsed boot time.
    pub(crate) const fn new(epoch: u32) -> Self {
        Self {
            epoch,
            anchor: 0,
            last: None,
        }
    }

    /// Re-anchor to the host's UTC and the corresponding local uptime.
    pub(crate) fn set_utc(&mut self, utc: u32, uptime_secs: u64) {
        self.epoch = utc;
        self.anchor = uptime_secs;
    }

    /// Advance even if two adverts start in the same second or UTC moves back.
    pub(crate) fn next(&mut self, uptime_secs: u64) -> u32 {
        let elapsed = u32::try_from(uptime_secs.saturating_sub(self.anchor)).unwrap_or(u32::MAX);
        let estimate = self.epoch.saturating_add(elapsed);
        let timestamp = self
            .last
            .map_or(estimate, |last| estimate.max(last.saturating_add(1)));
        self.last = Some(timestamp);
        timestamp
    }
}

/// Encode the upstream signed message from its original bytes. No field
/// normalization (including name trimming) can precede signature verification.
fn signed_message(
    header: &[u8],
    app: &[u8],
    out: &mut [u8; ADVERT_SIGNED_HEADER + MAX_ADVERT_APP],
) -> Option<usize> {
    if app.len() > MAX_ADVERT_APP {
        return None;
    }
    out[..ADVERT_SIGNED_HEADER].copy_from_slice(header);
    let len = ADVERT_SIGNED_HEADER + app.len();
    out[ADVERT_SIGNED_HEADER..len].copy_from_slice(app);
    Some(len)
}

/// Build the upstream zero-hop advert with a RAM-only Ed25519 key. Return the
/// exact FIFO length, or None if the packet cannot fit the supplied frame.
pub(crate) fn advert(key: &SigningKey, timestamp: u32, frame: &mut [u8]) -> Option<usize> {
    let public = key.verifying_key().to_bytes();
    let flags = ADVERT_HAS_NAME | NodeType::CHAT.0;
    let mut app = [flags; 1 + NODE_NAME.len()];
    app[1..].copy_from_slice(NODE_NAME);
    let mut header = [0; ADVERT_SIGNED_HEADER];
    header[..public.len()].copy_from_slice(&public);
    header[public.len()..].copy_from_slice(&timestamp.to_le_bytes());
    let mut message = [0; ADVERT_SIGNED_HEADER + MAX_ADVERT_APP];
    let len = signed_message(&header, &app, &mut message)?;
    let signature = key.sign(&message[..len]).to_bytes();
    encode_packet_into(
        &Packet {
            route: RouteType::Direct,
            version: CURRENT_PAYLOAD_VERSION,
            transport_codes: None,
            path: Path::new(1, &[]).ok()?,
            payload: Payload::Advert(Advert {
                public_key: &public,
                timestamp,
                signature: &signature,
                app_data: Some(AdvertAppData {
                    flags,
                    location: None,
                    feature1: None,
                    feature2: None,
                    remainder: NODE_NAME,
                }),
            }),
        },
        frame,
    )
    .ok()
}

/// Verify an advert that arrived without a relay hop. A valid routed advert
/// still counts as received, but provides no peer target for a zero-hop ping.
pub(crate) fn verified_peer(frame: &[u8], packet: &Packet<'_>) -> Option<[u8; 32]> {
    let Payload::Advert(advert) = packet.payload else {
        return None;
    };
    if !packet.path.bytes.is_empty() {
        return None;
    }
    let offset = HEADER_BYTES + usize::from(packet.route.is_transport()) * TRANSPORT_BYTES;
    let payload = frame.get(offset..)?;
    let mut message = [0; ADVERT_SIGNED_HEADER + MAX_ADVERT_APP];
    let len = signed_message(
        payload.get(..ADVERT_SIGNED_HEADER)?,
        payload.get(ADVERT_APP_OFFSET..)?,
        &mut message,
    )?;
    let key = VerifyingKey::from_bytes(advert.public_key).ok()?;
    key.verify_strict(&message[..len], &Signature::from_bytes(advert.signature))
        .ok()?;
    Some(*advert.public_key)
}

/// One upstream TRACE transaction's correlation fields, echoed in a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TraceToken {
    /// Caller-supplied transaction tag.
    pub(crate) tag: u32,
    /// Caller-supplied correlation code, echoed without interpretation.
    pub(crate) auth: u32,
}

/// A version-one direct TRACE for exactly one target. Upstream encodes the
/// consumed hop's signed SNR in the outer path when the frame comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Trace<'a> {
    /// Correlation fields from the requesting node.
    pub(crate) token: TraceToken,
    /// Encoded target-prefix length.
    flags: u8,
    /// Target prefix at the end of the TRACE payload.
    target: &'a [u8],
    /// None for an unconsumed request, or the target's SNR in quarter-dB units.
    pub(crate) reply_snr: Option<i8>,
}

impl<'a> Trace<'a> {
    /// Decode only non-transport, single-target TRACE frames supported by the
    /// upstream forwarding and receive logic. Reject mismatched length fields.
    pub(crate) fn decode(packet: &Packet<'a>) -> Option<Self> {
        if packet.route != RouteType::Direct
            || packet.version != CURRENT_PAYLOAD_VERSION
            || packet.path.hash_size != 1
            || packet.path.bytes.len() > 1
        {
            return None;
        }
        let Payload::Opaque {
            kind: PayloadType::Trace,
            bytes,
        } = packet.payload
        else {
            return None;
        };
        let flags = *bytes.get(TRACE_HEADER - 1)?;
        let target = bytes.get(TRACE_HEADER..)?;
        if flags & !TRACE_SIZE_MASK != 0 || target.len() != 1 << (flags & TRACE_SIZE_MASK) {
            return None;
        }
        Some(Self {
            token: TraceToken {
                tag: u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?),
                auth: u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?),
            },
            flags,
            target,
            reply_snr: packet.path.bytes.first().map(|byte| *byte as i8),
        })
    }

    /// Encode one direct ping for a verified one-byte peer prefix.
    pub(crate) fn ping(token: TraceToken, prefix: &'a [u8; 1], frame: &mut [u8]) -> Option<usize> {
        Self {
            token,
            flags: PING_FLAGS,
            target: prefix,
            reply_snr: None,
        }
        .encode(frame)
    }

    /// Accept a response only for the outstanding correlation and target.
    pub(crate) fn matches_ping(self, token: TraceToken, prefix: u8) -> bool {
        self.reply_snr.is_some() && self.token == token && self.target == [prefix]
    }

    /// Encode the terminal reply only when this is an unconsumed TRACE naming
    /// our boot key. The reply contains one measured SNR and no forwarding path.
    pub(crate) fn reply(
        self,
        own_key: &[u8; 32],
        snr_quarter_db: i8,
        frame: &mut [u8],
    ) -> Option<usize> {
        if self.reply_snr.is_some() || !own_key.starts_with(self.target) {
            return None;
        }
        Self {
            reply_snr: Some(snr_quarter_db),
            ..self
        }
        .encode(frame)
    }

    /// Serialize the TRACE body through the pinned MeshCore frame codec.
    fn encode(self, frame: &mut [u8]) -> Option<usize> {
        let mut payload = [0; TRACE_HEADER + MAX_TRACE_PREFIX];
        payload[..4].copy_from_slice(&self.token.tag.to_le_bytes());
        payload[4..8].copy_from_slice(&self.token.auth.to_le_bytes());
        payload[TRACE_HEADER - 1] = self.flags;
        let len = TRACE_HEADER + self.target.len();
        payload[TRACE_HEADER..len].copy_from_slice(self.target);
        let snr = self.reply_snr.map(|value| value as u8);
        encode_packet_into(
            &Packet {
                route: RouteType::Direct,
                version: CURRENT_PAYLOAD_VERSION,
                transport_codes: None,
                path: Path::new(1, snr.as_slice()).ok()?,
                payload: Payload::Opaque {
                    kind: PayloadType::Trace,
                    bytes: &payload[..len],
                },
            },
            frame,
        )
        .ok()
    }
}

/// Circular radio traffic can repeat one request many times. Retain every
/// answered correlation for the lifetime of a single test window.
pub(crate) struct Replay {
    /// Compact table whose valid entries are the first `len` slots.
    seen: [TraceToken; REPLAY_SLOTS],
    /// Number of answered request correlations.
    len: usize,
}

impl Replay {
    /// Start a fresh, empty reply table on Start Test.
    pub(crate) const fn new() -> Self {
        Self {
            seen: [TraceToken { tag: 0, auth: 0 }; REPLAY_SLOTS],
            len: 0,
        }
    }

    /// Clear the previous Test window without copying the backing table.
    pub(crate) fn clear(&mut self) {
        self.len = 0;
    }

    /// Return true exactly once per correlation while the session has room.
    pub(crate) fn allow(&mut self, token: TraceToken) -> bool {
        if self.len == self.seen.len() || self.seen[..self.len].contains(&token) {
            return false;
        }
        self.seen[self.len] = token;
        self.len += 1;
        true
    }
}

/// A verified key heard directly, with recency sampled from the local clock.
#[derive(Clone, Copy)]
struct Peer {
    /// Full Ed25519 key for distinguishing peers with the same first byte.
    key: [u8; 32],
    /// Last packet from this key, in uptime seconds.
    heard: u64,
    /// Most recent conflicting verified key heard on this prefix.
    collision: Option<u64>,
}

impl Peer {
    /// Expire observations against local reception time independent of remote UTC.
    fn recent(heard: u64, now: u64) -> bool {
        now.saturating_sub(heard) < PEER_MAX_AGE_SECS
    }
}

/// Boot-local observations of verified zero-hop adverts on the diagnostic channel.
pub(crate) struct Peers {
    /// Never evict a still-recent prefix or its collision evidence.
    slots: [Option<Peer>; PEER_SLOTS],
}

impl Peers {
    /// Start with no known peers. Only signature-verified keys are recorded.
    pub(crate) const fn new() -> Self {
        Self {
            slots: [None; PEER_SLOTS],
        }
    }

    /// Record one directly heard key. Preserve the old key while it's recent
    /// so a collision can suppress both candidates until one ages out.
    pub(crate) fn observe(&mut self, key: [u8; 32], now: u64) {
        if let Some(peer) = self
            .slots
            .iter_mut()
            .flatten()
            .find(|peer| peer.key[0] == key[0])
        {
            if peer.key == key {
                peer.heard = now;
            } else if Peer::recent(peer.heard, now) {
                peer.collision = Some(now);
            } else {
                peer.key = key;
                peer.heard = now;
                // A recently observed conflicting key may still be on this prefix.
            }
            return;
        }
        if let Some(slot) = self.slots.iter_mut().find(|slot| {
            slot.is_none_or(|peer| {
                !Peer::recent(peer.heard, now)
                    && peer.collision.is_none_or(|seen| !Peer::recent(seen, now))
            })
        }) {
            *slot = Some(Peer {
                key,
                heard: now,
                collision: None,
            });
        }
    }

    /// Check the prefix again before launching a queued ping. The table can
    /// hear another advert while a previous peer's reply is pending.
    pub(crate) fn unique_recent(&self, prefix: u8, own_prefix: u8, now: u64) -> bool {
        prefix != own_prefix
            && self.slots.iter().flatten().any(|peer| {
                peer.key[0] == prefix
                    && Peer::recent(peer.heard, now)
                    && peer.collision.is_none_or(|seen| !Peer::recent(seen, now))
            })
    }

    /// Snapshot at most three candidates and count recent ambiguous prefixes.
    pub(crate) fn candidates(&self, own_prefix: u8, now: u64) -> ([Option<u8>; MAX_PINGS], usize) {
        let mut chosen = [None; MAX_PINGS];
        let mut next = 0;
        let mut ambiguous = 0;
        for peer in self
            .slots
            .iter()
            .flatten()
            .filter(|peer| Peer::recent(peer.heard, now))
        {
            let prefix = peer.key[0];
            if !self.unique_recent(prefix, own_prefix, now) {
                ambiguous += 1;
            } else if next < chosen.len() {
                chosen[next] = Some(prefix);
                next += 1;
            }
        }
        (chosen, ambiguous)
    }
}

/// A bounded radio window requested by the touch card or the host CDC client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    /// USB correlation ID. The screen and unattended passive bench reserve zero.
    pub(crate) id: u32,
    /// Listen, Test, or explicitly opted-in active host diagnostics.
    pub(crate) mode: Mode,
    /// Host UTC in Unix seconds when it is available.
    pub(crate) utc: Option<u32>,
}

/// The only application commands accepted on native USB CDC OUT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// Request one session on the same path as the screen controls.
    Start(Request),
    /// Stop the matching USB session after the current bounded chip operation.
    Stop(u32),
}

impl Command {
    /// Parse a complete bounded ASCII line. Only a nonzero request ID and an
    /// explicit mode can start RF diagnostics. Reject extra tokens.
    pub(crate) fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_ascii_whitespace();
        if words.next()? != "meshcore" {
            return None;
        }
        let action = words.next()?;
        let id = words.next()?.parse().ok().filter(|id| *id != 0)?;
        let command = match action {
            "start" => {
                let mode = match words.next()? {
                    "listen" => Mode::Listen,
                    "test" => Mode::Test,
                    "active" => Mode::Active,
                    _ => return None,
                };
                // Zero is the sentinel for a host without a usable UTC clock.
                let seconds = words.next()?.parse().ok()?;
                let utc = (seconds != 0).then_some(seconds);
                Self::Start(Request { id, mode, utc })
            }
            "stop" => Self::Stop(id),
            _ => return None,
        };
        (words.next().is_none()).then_some(command)
    }
}
