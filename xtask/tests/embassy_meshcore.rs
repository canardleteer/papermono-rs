//! Cross-check the firmware's MeshCore framing and window policy on the host.

use std::future::Future;
#[allow(dead_code)]
#[path = "../../firmware/embassy-debug/src/meshcore.rs"]
mod meshcore;

use ed25519_dalek::SigningKey;
use meshcore::{AdvertClock, Command, Mode, Peers, Replay, Trace, TraceToken};
use meshpkt_rs::{decode_packet, Payload, RouteType};

fn bytes(hex: &str) -> Vec<u8> {
    let hex: String = hex.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
        .collect()
}

#[test]
fn accepts_upstream_captured_advert_and_rejects_bad_signature_and_relay() {
    // meshpkt-rs fe4fd71, tests/roundtrip.rs, decodes_real_advert_and_round_trips_losslessly.
    let capture = bytes(concat!(
        "11007E7662676F7F0850A8A355BAAFBFC1EB7B4174C340442D7D7161C9474A2C9400",
        "6CE7CF682E58408DD8FCC51906ECA98EBF94A037886BDADE7ECD09FD92B839491DF38",
        "09C9454F5286D1D3370AC31A34593D569E9A042A3B41FD331DFFB7E18599CE1E6099",
        "2A076D50238C5B8F85757375354522F50756765744D65736820436F75676172"
    ));
    let packet = decode_packet(&capture).unwrap();
    assert_eq!(meshcore::verified_peer(&capture, &packet).unwrap()[0], 0x7e);
    let mut changed = capture.clone();
    *changed.last_mut().unwrap() ^= 1;
    assert!(meshcore::verified_peer(&changed, &decode_packet(&changed).unwrap()).is_none());

    let mut relayed = capture;
    relayed[1] = 1;
    relayed.insert(2, 0x42);
    assert!(meshcore::verified_peer(&relayed, &decode_packet(&relayed).unwrap()).is_none());
}

#[test]
fn advert_matches_meshcore_create_advert_and_send_zero_hop() {
    // RFC 8032 test key. OpenSSL signs Mesh.cpp's public key + LE timestamp + app data.
    let seed = bytes("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60");
    let key = SigningKey::from_bytes(seed.as_slice().try_into().unwrap());
    let expected = bytes(concat!(
        "1200d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a6ce7cf68",
        "065e28ab224185f335dcabbfac3cde83bc57193a20ebee428a3d53224fc993c8e1488d376",
        "943cc86fd6087ab5031357412d55a5231a6da7481bc63442e6b08018150617065724d6f6e6f"
    ));
    let mut encoded = [0; meshcore::FRAME_BYTES];
    let count = meshcore::advert(&key, 1_758_455_660, &mut encoded).unwrap();
    assert_eq!(&encoded[..count], expected);
    let packet = decode_packet(&encoded[..count]).unwrap();
    assert_eq!(packet.route, RouteType::Direct);
    assert!(packet.path.bytes.is_empty());
    let Payload::Advert(advert) = packet.payload else {
        panic!("expected ADVERT")
    };
    assert_eq!(
        advert.app_data.unwrap().name().unwrap().unwrap(),
        "PaperMono"
    );
    assert!(meshcore::verified_peer(&encoded[..count], &packet).is_some());
}

#[test]
fn trace_matches_upstream_create_trace_send_direct_and_terminal_path_snr() {
    // Mesh.cpp createTrace(0x12345678, 0x90ab34ef, 0), sendDirect([0x42])
    // followed by onRecvPacket with one matching hop and -5.0 dB SNR.
    let request = bytes("26 00 78563412 ef34ab90 00 42");
    let reply = bytes("26 01 ec 78563412 ef34ab90 00 42");
    let token = TraceToken {
        tag: 0x12345678,
        auth: 0x90ab34ef,
    };
    let mut buf = [0; meshcore::FRAME_BYTES];
    let len = Trace::ping(token, &[0x42], &mut buf).unwrap();
    assert_eq!(&buf[..len], request);

    let trace = Trace::decode(&decode_packet(&request).unwrap()).unwrap();
    assert!(!trace.matches_ping(token, 0x42));
    assert_eq!(trace.reply(&[0x41; 32], -20, &mut buf), None);
    let len = trace.reply(&[0x42; 32], -20, &mut buf).unwrap();
    assert_eq!(&buf[..len], reply);

    let finished = Trace::decode(&decode_packet(&reply).unwrap()).unwrap();
    assert_eq!(finished.reply_snr, Some(-20));
    assert!(finished.matches_ping(token, 0x42));
    assert!(!finished.matches_ping(TraceToken { auth: 0, ..token }, 0x42));
    assert!(!finished.matches_ping(token, 0x43));
    assert_eq!(finished.reply(&[0x42; 32], -12, &mut buf), None);
}

#[test]
fn rejects_malformed_trace_and_unrelated_routes() {
    for bad in [
        "26 00 78563412 ef34ab90",
        "26 00 78563412 ef34ab90 01 42",
        "26 00 78563412 ef34ab90 00 42 43",
        "26 02 ec ed 78563412 ef34ab90 00 42",
        "26 00 78563412 ef34ab90 ff 42",
        "25 00 78563412 ef34ab90 00 42",
        "66 00 78563412 ef34ab90 00 42",
        "27 01000200 00 78563412 ef34ab90 00 42",
    ] {
        let frame = bytes(bad);
        assert!(
            decode_packet(&frame)
                .ok()
                .and_then(|packet| Trace::decode(&packet))
                .is_none(),
            "{bad}"
        );
    }
    let long_hash = bytes("26 00 78563412 ef34ab90 01 42 42");
    let trace = Trace::decode(&decode_packet(&long_hash).unwrap()).unwrap();
    assert!(trace.reply(&[0x42; 32], 3, &mut [0; 255]).is_some());
}

#[test]
fn replies_are_deduplicated_and_listen_has_no_transmit_permission() {
    assert!(!Mode::Listen.transmits());
    assert!(Mode::Test.transmits());
    assert!(Mode::Active.transmits());
    let mut replay = Replay::new();
    let token = TraceToken { tag: 7, auth: 2 };
    assert!(replay.allow(token));
    assert!(!replay.allow(token));
    assert!(replay.allow(TraceToken { auth: 3, ..token }));
    replay.clear();
    assert!(replay.allow(token));
}

#[test]
fn ping_selection_is_recent_unique_bounded_and_skips_collisions() {
    let mut peers = Peers::new();
    peers.observe([42; 32], 1);
    let mut collision = [43; 32];
    collision[0] = 42;
    peers.observe(collision, 2);
    for id in 1..=6 {
        peers.observe([id; 32], 30);
    }
    peers.observe([11; 32], 1);
    assert_eq!(peers.candidates(1, 32), ([Some(2), Some(3), Some(4)], 2));
    assert!(!peers.unique_recent(42, 1, 32));
    assert!(!peers.unique_recent(11, 1, 124));
    assert_eq!(peers.candidates(1, 151), ([None; 3], 0));
}

#[test]
fn retry_requires_a_first_transient_error_and_successful_rollback() {
    assert!(meshcore::retry_startup(1, true, true));
    assert!(!meshcore::retry_startup(1, true, false));
    assert!(!meshcore::retry_startup(1, false, true));
    assert!(!meshcore::retry_startup(2, true, true));
}

#[test]
fn every_exit_awaits_cleanup_and_faults_keep_their_original_reason() {
    use std::cell::Cell;
    use std::task::Poll;

    for result in [
        Ok("touch"),
        Ok("navigation"),
        Ok("sleep"),
        Ok("expired"),
        Ok("host"),
        Err("spi"),
    ] {
        let polled = Cell::new(0);
        let shutdown = std::future::poll_fn(|cx| {
            polled.set(polled.get() + 1);
            if polled.get() == 1 {
                cx.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(false)
            }
        });
        let future = meshcore::park_after(result, shutdown, "unverified");
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert_eq!(future.as_mut().poll(&mut cx), Poll::Pending);
        assert_eq!(
            future.as_mut().poll(&mut cx),
            Poll::Ready((result.and(Err("unverified")), false))
        );
    }
}

#[test]
fn utc_is_anchored_to_uptime_and_bare_or_late_commands_have_no_implicit_active_mode() {
    let mut clock = AdvertClock::new(1000);
    assert_eq!(clock.next(2), 1002);
    assert_eq!(clock.next(2), 1003);
    clock.set_utc(2000, 50);
    assert_eq!(clock.next(51), 2001);
    assert!(Command::parse("meshcore start 7").is_none());
    assert!(Command::parse("meshcore start 0 active 100").is_none());
    assert!(Command::parse("meshcore start 7 listen invalid").is_none());
    assert!(Command::parse("meshcore start 7 listen 42 extra").is_none());
    assert!(
        matches!(Command::parse("meshcore start 7 listen 0"), Some(Command::Start(request))
        if request.mode == Mode::Listen && request.utc.is_none())
    );
    assert_eq!(Command::parse("meshcore stop 7\r"), Some(Command::Stop(7)));
}
