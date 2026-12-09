//! Argon2id key derivation and one-time parameter calibration.

use std::time::{Duration, Instant};

use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;
use rand::rngs::OsRng;
use secrecy::{ExposeSecretMut, SecretBox};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const KEY_LEN: usize = 32;
pub const SALT_LEN: usize = 16;

/// The 256-bit vault key. Lives on the heap inside `SecretBox`, which zeroes it
/// on drop and keeps it out of `Debug` output.
pub type MasterKey = SecretBox<[u8; KEY_LEN]>;

/// Argon2id cost parameters, stored in the vault's `meta` table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KdfParams {
    /// Memory cost in KiB.
    pub m_cost_kib: u32,
    /// Number of passes.
    pub t_cost: u32,
    /// Degree of parallelism (lanes).
    pub p_cost: u32,
}

impl KdfParams {
    /// Memory used for calibration and real vaults: 64 MiB.
    pub const DEFAULT_MEMORY_KIB: u32 = 64 * 1024;
    /// Never accept fewer passes than this from calibration.
    pub const MIN_T_COST: u32 = 2;
    /// Upper bound so a very fast machine doesn't produce absurd values.
    pub const MAX_T_COST: u32 = 64;

    /// Lower bounds accepted when *reading* a vault, so a tampered `meta` row
    /// can't silently downgrade the KDF to something trivial.
    const FLOOR_MEMORY_KIB: u32 = 8;

    /// Cheap parameters for tests only. Never use these for a real vault.
    pub const INSECURE_FOR_TESTS: KdfParams = KdfParams {
        m_cost_kib: 8,
        t_cost: 1,
        p_cost: 1,
    };

    /// Measure this machine and pick `t_cost` so one derivation takes roughly
    /// `target` (Hoshii uses 0.5 s) at 64 MiB of memory.
    pub fn calibrate(target: Duration) -> Result<KdfParams> {
        let probe = KdfParams {
            m_cost_kib: Self::DEFAULT_MEMORY_KIB,
            t_cost: 1,
            p_cost: 1,
        };
        let salt = [0u8; SALT_LEN];
        // Warm-up run (page faults for the first big allocation skew timing).
        derive_key(b"calibration", &salt, &probe)?;

        // Median of three runs: CPU boost/throttling makes single runs noisy.
        let time = |p: &KdfParams| -> Result<f64> {
            let mut runs = [0f64; 3];
            for r in &mut runs {
                let start = Instant::now();
                derive_key(b"calibration", &salt, p)?;
                *r = start.elapsed().as_secs_f64().max(0.001);
            }
            runs.sort_by(f64::total_cmp);
            Ok(runs[1])
        };
        let clamp = |t: f64| (t.round() as u32).clamp(Self::MIN_T_COST, Self::MAX_T_COST);

        // First estimate from a single pass (includes fixed allocation cost, so
        // it overestimates per-pass time), then refine once at the estimate.
        let first = KdfParams { t_cost: clamp(target.as_secs_f64() / time(&probe)?), ..probe };
        let ratio = target.as_secs_f64() / time(&first)?;
        Ok(KdfParams { t_cost: clamp(first.t_cost as f64 * ratio), ..probe })
    }

    pub(crate) fn validate(&self) -> Result<()> {
        let ok = self.m_cost_kib >= Self::FLOOR_MEMORY_KIB
            && self.m_cost_kib <= 4 * 1024 * 1024
            && (1..=Self::MAX_T_COST).contains(&self.t_cost)
            && (1..=16).contains(&self.p_cost);
        if ok { Ok(()) } else { Err(Error::CorruptMeta) }
    }
}

/// A fresh random salt from the OS CSPRNG.
pub fn random_salt() -> [u8; SALT_LEN] {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    salt
}

/// Derive the 32-byte vault key from a password with Argon2id.
pub fn derive_key(password: &[u8], salt: &[u8; SALT_LEN], params: &KdfParams) -> Result<MasterKey> {
    params.validate()?;
    let argon_params = Params::new(params.m_cost_kib, params.t_cost, params.p_cost, Some(KEY_LEN))
        .map_err(|_| Error::Crypto)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);

    let mut key: MasterKey = SecretBox::new(Box::new([0u8; KEY_LEN]));
    argon
        .hash_password_into(password, salt, key.expose_secret_mut())
        .map_err(|_| Error::Crypto)?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    const P: KdfParams = KdfParams::INSECURE_FOR_TESTS;

    #[test]
    fn derivation_is_deterministic() {
        let salt = [7u8; SALT_LEN];
        let a = derive_key(b"hunter2", &salt, &P).unwrap();
        let b = derive_key(b"hunter2", &salt, &P).unwrap();
        assert_eq!(a.expose_secret(), b.expose_secret());
    }

    #[test]
    fn salt_and_password_change_the_key() {
        let k = derive_key(b"hunter2", &[1u8; SALT_LEN], &P).unwrap();
        let other_salt = derive_key(b"hunter2", &[2u8; SALT_LEN], &P).unwrap();
        let other_pw = derive_key(b"hunter3", &[1u8; SALT_LEN], &P).unwrap();
        assert_ne!(k.expose_secret(), other_salt.expose_secret());
        assert_ne!(k.expose_secret(), other_pw.expose_secret());
    }

    #[test]
    fn salts_are_random() {
        assert_ne!(random_salt(), random_salt());
    }

    #[test]
    fn rejects_out_of_range_params() {
        let bad = KdfParams { m_cost_kib: 0, t_cost: 1, p_cost: 1 };
        assert!(matches!(derive_key(b"x", &[0; SALT_LEN], &bad), Err(Error::CorruptMeta)));
    }
}
