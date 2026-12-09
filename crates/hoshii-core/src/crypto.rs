//! XChaCha20-Poly1305 authenticated encryption with random 24-byte nonces.
//!
//! XChaCha's 192-bit nonce is large enough that picking it at random for every
//! message is safe; there is no counter to persist or to get wrong after a
//! crash or (later) across synced devices.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use rand::RngCore;
use rand::rngs::OsRng;
use secrecy::ExposeSecret;
use zeroize::Zeroizing;

use crate::error::{Error, Result};
use crate::kdf::MasterKey;

pub const NONCE_LEN: usize = 24;

/// Ciphertext (including the 16-byte Poly1305 tag) and the nonce used.
#[derive(Debug, Clone)]
pub struct Sealed {
    pub ciphertext: Vec<u8>,
    pub nonce: [u8; NONCE_LEN],
}

fn cipher(key: &MasterKey) -> XChaCha20Poly1305 {
    XChaCha20Poly1305::new(Key::from_slice(key.expose_secret()))
}

/// Encrypt `plaintext`, authenticating `aad` alongside it.
pub fn encrypt(key: &MasterKey, plaintext: &[u8], aad: &[u8]) -> Result<Sealed> {
    let mut nonce = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let ciphertext = cipher(key)
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plaintext, aad })
        .map_err(|_| Error::Crypto)?;
    Ok(Sealed { ciphertext, nonce })
}

/// Decrypt and verify. Any change to the ciphertext, nonce, `aad` or a wrong
/// key yields [`Error::Tampered`]. The plaintext is wiped when dropped.
pub fn decrypt(key: &MasterKey, ciphertext: &[u8], nonce: &[u8], aad: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if nonce.len() != NONCE_LEN {
        return Err(Error::Tampered);
    }
    cipher(key)
        .decrypt(XNonce::from_slice(nonce), Payload { msg: ciphertext, aad })
        .map(Zeroizing::new)
        .map_err(|_| Error::Tampered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::SecretBox;
    use std::collections::HashSet;

    fn key(byte: u8) -> MasterKey {
        SecretBox::new(Box::new([byte; 32]))
    }

    #[test]
    fn round_trip() {
        let k = key(1);
        let sealed = encrypt(&k, b"correct horse battery staple", b"aad").unwrap();
        assert_ne!(&sealed.ciphertext[..], b"correct horse battery staple");
        let plain = decrypt(&k, &sealed.ciphertext, &sealed.nonce, b"aad").unwrap();
        assert_eq!(&plain[..], b"correct horse battery staple");
    }

    #[test]
    fn wrong_key_is_rejected() {
        let sealed = encrypt(&key(1), b"secret", b"").unwrap();
        let res = decrypt(&key(2), &sealed.ciphertext, &sealed.nonce, b"");
        assert!(matches!(res, Err(Error::Tampered)));
    }

    #[test]
    fn tampered_ciphertext_is_rejected() {
        let k = key(1);
        let sealed = encrypt(&k, b"secret", b"").unwrap();
        for i in 0..sealed.ciphertext.len() {
            let mut ct = sealed.ciphertext.clone();
            ct[i] ^= 0x01;
            assert!(matches!(decrypt(&k, &ct, &sealed.nonce, b""), Err(Error::Tampered)), "byte {i}");
        }
        let mut truncated = sealed.ciphertext.clone();
        truncated.pop();
        assert!(decrypt(&k, &truncated, &sealed.nonce, b"").is_err());
    }

    #[test]
    fn tampered_nonce_or_aad_is_rejected() {
        let k = key(1);
        let sealed = encrypt(&k, b"secret", b"entry-1").unwrap();
        let mut nonce = sealed.nonce;
        nonce[0] ^= 0x80;
        assert!(decrypt(&k, &sealed.ciphertext, &nonce, b"entry-1").is_err());
        assert!(decrypt(&k, &sealed.ciphertext, &sealed.nonce, b"entry-2").is_err());
        assert!(decrypt(&k, &sealed.ciphertext, &sealed.nonce[..12], b"entry-1").is_err());
    }

    #[test]
    fn nonces_are_unique() {
        let k = key(1);
        let nonces: HashSet<[u8; NONCE_LEN]> =
            (0..10_000).map(|_| encrypt(&k, b"same message", b"").unwrap().nonce).collect();
        assert_eq!(nonces.len(), 10_000);
    }

    #[test]
    fn same_plaintext_gives_different_ciphertext() {
        let k = key(1);
        let a = encrypt(&k, b"same", b"").unwrap();
        let b = encrypt(&k, b"same", b"").unwrap();
        assert_ne!(a.ciphertext, b.ciphertext);
    }
}
