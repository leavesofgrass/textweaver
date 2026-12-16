//! Fuzz target: a position sync server's answer to a place sent
//! (`kosync::read_send`), with each status worth trying. Nothing may
//! panic; a time read is after 1970 and at most a day ahead.

#![no_main]

use libfuzzer_sys::fuzz_target;
use textweaver_catalog::kosync::{Sent, read_send};

const NOW: i64 = 1_797_000_000;

fuzz_target!(|data: &[u8]| {
    for status in [200, 201, 400, 401, 404, 429, 500] {
        if let Sent::Stored { time: Some(t) } = read_send(status, data, NOW) {
            assert!(t > 0 && t <= NOW + 86_400);
        }
    }
});
