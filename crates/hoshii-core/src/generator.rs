//! Password generator backed by the OS CSPRNG.

use rand::rngs::OsRng;
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

pub const UPPER: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
pub const LOWER: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
pub const DIGITS: &[u8] = b"0123456789";
pub const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.<>?/~";

pub const MIN_LENGTH: usize = 4;
pub const MAX_LENGTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratorOptions {
    pub length: usize,
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self { length: 20, upper: true, lower: true, digits: true, symbols: true }
    }
}

/// Generate a password. Every selected class appears at least once; all other
/// characters are drawn uniformly from the union of the selected classes, then
/// the whole string is shuffled.
pub fn generate_password(opts: &GeneratorOptions) -> Result<Zeroizing<String>> {
    let classes: Vec<&[u8]> = [
        (opts.upper, UPPER),
        (opts.lower, LOWER),
        (opts.digits, DIGITS),
        (opts.symbols, SYMBOLS),
    ]
    .into_iter()
    .filter_map(|(on, set)| on.then_some(set))
    .collect();

    if classes.is_empty() {
        return Err(Error::InvalidInput("select at least one character set"));
    }
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&opts.length) {
        return Err(Error::InvalidInput("length must be between 4 and 128"));
    }

    let pool: Vec<u8> = classes.concat();
    let mut rng = OsRng;
    let mut out: Zeroizing<Vec<u8>> = Zeroizing::new(Vec::with_capacity(opts.length));

    for class in &classes {
        out.push(*class.choose(&mut rng).ok_or(Error::Crypto)?);
    }
    while out.len() < opts.length {
        out.push(*pool.choose(&mut rng).ok_or(Error::Crypto)?);
    }
    out.shuffle(&mut rng);

    // All bytes are ASCII, so this cannot fail.
    let s = String::from_utf8(out.to_vec()).map_err(|_| Error::Crypto)?;
    Ok(Zeroizing::new(s))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(length: usize, upper: bool, lower: bool, digits: bool, symbols: bool) -> GeneratorOptions {
        GeneratorOptions { length, upper, lower, digits, symbols }
    }

    #[test]
    fn respects_length() {
        for len in [MIN_LENGTH, 12, 20, 64, MAX_LENGTH] {
            assert_eq!(generate_password(&opts(len, true, true, true, true)).unwrap().len(), len);
        }
    }

    #[test]
    fn only_uses_selected_charsets() {
        let cases: [(GeneratorOptions, &[&[u8]]); 4] = [
            (opts(64, true, false, false, false), &[UPPER]),
            (opts(64, false, true, false, false), &[LOWER]),
            (opts(64, false, false, true, false), &[DIGITS]),
            (opts(64, false, true, true, true), &[LOWER, DIGITS, SYMBOLS]),
        ];
        for (o, allowed) in cases {
            for _ in 0..50 {
                let pw = generate_password(&o).unwrap();
                assert!(pw.bytes().all(|b| allowed.iter().any(|set| set.contains(&b))), "{o:?}");
            }
        }
    }

    #[test]
    fn includes_every_selected_class() {
        for _ in 0..500 {
            let pw = generate_password(&opts(4, true, true, true, true)).unwrap();
            for set in [UPPER, LOWER, DIGITS, SYMBOLS] {
                assert!(pw.bytes().any(|b| set.contains(&b)));
            }
        }
    }

    #[test]
    fn outputs_differ() {
        let a = generate_password(&GeneratorOptions::default()).unwrap();
        let b = generate_password(&GeneratorOptions::default()).unwrap();
        assert_ne!(*a, *b);
    }

    #[test]
    fn rejects_bad_options() {
        assert!(generate_password(&opts(20, false, false, false, false)).is_err());
        assert!(generate_password(&opts(3, true, true, true, true)).is_err());
        assert!(generate_password(&opts(129, true, true, true, true)).is_err());
    }
}
