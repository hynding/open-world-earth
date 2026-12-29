//! Numbers nobody can guess.

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::io::Read;

/// Where Unix systems give out random bytes fit for secrets.
const RANDOM_BYTES: &str = "/dev/urandom";

/// A number nobody can guess, for something such as an invitation. `None` where
/// the system would give none.
pub fn secret_number() -> Option<u128> {
    if cfg!(unix) {
        let mut bytes = [0; 16];
        let mut source = std::fs::File::open(RANDOM_BYTES).ok()?;
        source.read_exact(&mut bytes).ok()?;
        return Some(u128::from_le_bytes(bytes));
    }
    // Elsewhere the standard library draws the keys of its hashers from the
    // system's source for secrets. What a hasher with a secret key makes of a
    // number tells neither the key nor what it makes of another number.
    let half = |number: u8| u128::from(RandomState::new().hash_one(number));
    Some((half(0) << 64) | half(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_numbers_are_alike() {
        let drawn: std::collections::BTreeSet<_> =
            (0..100).filter_map(|_| secret_number()).collect();
        assert_eq!(drawn.len(), 100);
        // Not one bit is the same in all of them.
        let (ones, zeros) = drawn.iter().fold((!0, !0), |(ones, zeros), number| {
            (ones & number, zeros & !number)
        });
        assert_eq!((ones, zeros), (0, 0));
    }
}
