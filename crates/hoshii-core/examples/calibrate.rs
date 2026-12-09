//! Show the Argon2id parameters Hoshii would pick on this machine.
//!
//! cargo run --release -p hoshii-core --example calibrate

use std::time::{Duration, Instant};

use hoshii_core::KdfParams;
use hoshii_core::kdf::{SALT_LEN, derive_key};

fn main() {
    let params = KdfParams::calibrate(Duration::from_millis(500)).expect("calibration failed");
    println!("calibrated: {params:?}");
    let start = Instant::now();
    derive_key(b"example password", &[0u8; SALT_LEN], &params).expect("derive failed");
    println!("one derivation took {:?}", start.elapsed());
}
