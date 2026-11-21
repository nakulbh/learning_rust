//! One backup, many Solana accounts.
//!
//! Without hierarchical derivation, N accounts means N secrets to back up.
//! `BIP-32` / `SLIP-0010` derive those accounts from one 64-byte seed.
//! Solana's common path is fully hardened because ed25519 has no public
//! parent-to-child derivation:
//!
//! `m/44'/501'/account'/0'`
//!
//! `44` is the `BIP-44` purpose, `501` is Solana's coin type, `account` picks
//! the account, and the last `0'` is the external chain. Ethereum's coin type
//! is `60` and it uses secp256k1, so this lab refuses those paths.

use std::str::FromStr;

use zeroize::Zeroize;

use crate::error::Error;
use crate::secret::{Seed, SigningMaterial, SolanaAddress};

/// Largest batch [`derive_addresses`] will walk. One-off indexes can be higher.
pub const MAX_LAB_ACCOUNTS: u8 = 8;

/// Solana's `SLIP-0044` coin type.
pub const SOLANA_COIN_TYPE: u32 = 501;

/// `BIP-44` purpose.
pub const BIP44_PURPOSE: u32 = 44;

/// How many independent secrets a backup scheme forces you to store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackupSize {
    /// Secrets you must not lose.
    pub secrets: u32,
}

/// N loose keys means N backups.
#[must_use]
pub const fn loose_key_backup(accounts: u32) -> BackupSize {
    BackupSize { secrets: accounts }
}

/// An HD wallet backs up the seed (or the phrase that produces it), once.
#[must_use]
pub const fn hd_backup() -> BackupSize {
    BackupSize { secrets: 1 }
}

/// Index of one Solana account on `m/44'/501'/index'/0'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountIndex(u32);

impl AccountIndex {
    /// Build an index that can be hardened.
    ///
    /// # Errors
    ///
    /// Returns [`Error::AccountIndexTooLarge`] when `index` does not fit in 31 bits.
    pub const fn new(index: u32) -> Result<Self, Error> {
        if index >= 0x8000_0000 {
            return Err(Error::AccountIndexTooLarge);
        }
        Ok(Self(index))
    }

    /// Numeric account index.
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }

    /// Canonical Solana path for this account.
    #[must_use]
    pub fn path(self) -> String {
        format!("m/44'/501'/{}'/0'", self.0)
    }
}

/// Parse `m/44'/501'/account'/0'`.
///
/// # Errors
///
/// Returns [`Error::SoftDerivation`] when any step omits `'`.
/// Returns [`Error::NotSolana`] when the purpose or coin type is something else.
/// Returns [`Error::InvalidPath`] when the shape is wrong.
pub fn parse_solana_path(path: &str) -> Result<AccountIndex, Error> {
    let Some(rest) = path.strip_prefix("m/") else {
        return Err(Error::InvalidPath {
            path: path.to_owned(),
        });
    };
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() != 4 {
        return Err(Error::InvalidPath {
            path: path.to_owned(),
        });
    }
    let numbers = [
        hardened_component(path, parts[0])?,
        hardened_component(path, parts[1])?,
        hardened_component(path, parts[2])?,
        hardened_component(path, parts[3])?,
    ];
    if numbers[0] != BIP44_PURPOSE || numbers[1] != SOLANA_COIN_TYPE || numbers[3] != 0 {
        return Err(Error::NotSolana {
            path: path.to_owned(),
        });
    }
    AccountIndex::new(numbers[2]).map_err(|error| match error {
        Error::AccountIndexTooLarge => Error::InvalidPath {
            path: path.to_owned(),
        },
        other => other,
    })
}

fn hardened_component(path: &str, part: &str) -> Result<u32, Error> {
    let Some(number) = part.strip_suffix('\'') else {
        return Err(Error::SoftDerivation {
            path: path.to_owned(),
        });
    };
    number.parse::<u32>().map_err(|_| Error::InvalidPath {
        path: path.to_owned(),
    })
}

pub(crate) fn derive_material(
    seed: &Seed,
    account: AccountIndex,
) -> Result<SigningMaterial, Error> {
    let path = account.path();
    let parsed = slip10::BIP32Path::from_str(&path).map_err(|_| Error::DerivationFailed)?;
    let mut derived =
        slip10::derive_key_from_path(seed.as_bytes(), slip10::Curve::Ed25519, &parsed)
            .map_err(|_| Error::DerivationFailed)?;
    // `slip10::Key` keeps the secret in a public field. Take it and clear that field.
    let raw = derived.key;
    derived.key.zeroize();
    Ok(SigningMaterial::from_bytes(raw))
}

/// Derive the first `count` Solana addresses from one seed.
///
/// The returned values are public keys only.
///
/// # Errors
///
/// Returns [`Error::TooManyAccounts`] when `count` is above [`MAX_LAB_ACCOUNTS`].
/// Returns [`Error::DerivationFailed`] when `SLIP-0010` rejects the seed.
pub fn derive_addresses(seed: &Seed, count: u8) -> Result<Vec<SolanaAddress>, Error> {
    if count > MAX_LAB_ACCOUNTS {
        return Err(Error::TooManyAccounts);
    }
    let mut addresses = Vec::with_capacity(usize::from(count));
    for index in 0..count {
        let account = AccountIndex::new(u32::from(index))?;
        let material = derive_material(seed, account)?;
        addresses.push(material.address());
    }
    Ok(addresses)
}

#[cfg(test)]
mod tests {
    use super::{
        AccountIndex, MAX_LAB_ACCOUNTS, derive_addresses, hd_backup, loose_key_backup,
        parse_solana_path,
    };
    use crate::secret::{BIP39_ZERO_ENTROPY_PHRASE, Phrase};

    fn account(index: u32) -> AccountIndex {
        AccountIndex::new(index).expect("lab index fits")
    }

    #[test]
    fn task_01_small_rust_one_backup() {
        assert_eq!(loose_key_backup(4).secrets, 4);
        assert_eq!(hd_backup().secrets, 1);
        assert_eq!(loose_key_backup(0).secrets, 0);
    }

    #[test]
    fn task_01_small_solana_path_shape() {
        let parsed = parse_solana_path("m/44'/501'/3'/0'").expect("solana path");
        assert_eq!(parsed, account(3));
        assert_eq!(account(3).path(), "m/44'/501'/3'/0'");
        assert!(parse_solana_path("m/44'/501'/0'/0").is_err());
        assert!(parse_solana_path("m/44'/60'/0'/0'").is_err());
        assert!(parse_solana_path("m/44'/0'/0'/0/0").is_err());
        assert!(parse_solana_path("m/44'/501'/0'/0'/1'").is_err());
    }

    #[test]
    fn task_01_medium_four_accounts_from_one_seed() {
        let phrase = Phrase::parse(BIP39_ZERO_ENTROPY_PHRASE).expect("test vector");
        let seed = phrase.to_seed("").expect("empty passphrase");
        let first = derive_addresses(&seed, 4).expect("four accounts");
        let second = derive_addresses(&seed, 4).expect("deterministic");
        assert_eq!(first, second);
        assert_eq!(first.len(), 4);
        let mut unique = first.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(unique.len(), 4);
        assert!(derive_addresses(&seed, MAX_LAB_ACCOUNTS + 1).is_err());
        // Pinned from `cargo run -p where_do_i_keep_my_keys --example day_tour`.
        // Empty-passphrase BIP-39 vector, SLIP-0010 ed25519, m/44'/501'/i'/0'.
        // These are public. Do not send funds to them.
        let expected = [
            "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk",
            "Hh8QwFUA6MtVu1qAoq12ucvFHNwCcVTV7hpWjeY1Hztb",
            "7WktogJEd2wQ9eH2oWusmcoFTgeYi6rS632UviTBJ2jm",
            "3YqEpfo3c818GhvbQ1UmVY1nJxw16vtu4JB9peJXT94k",
        ];
        let printed: Vec<String> = first.iter().map(|address| address.to_base58()).collect();
        assert_eq!(printed, expected);
    }
}
